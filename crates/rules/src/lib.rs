#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

use domain::RuleEvidenceRef;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors returned while loading or validating `rules/lacin-rules-v1.yaml`.
#[derive(Debug, Error)]
pub enum RulesError {
    #[error("YAML deserialization error: {0}")]
    Yaml(#[from] serde_yaml::Error),
    #[error("unsupported rules schema_version: {0} (expected 1.0.0)")]
    UnsupportedSchemaVersion(String),
    #[error("rules list cannot be empty")]
    EmptyCatalog,
    #[error("duplicate rule id: {0}")]
    DuplicateRuleId(String),
    #[error("rule {rule_id}: missing mandatory sadelestirme_notu")]
    MissingSimplificationNote { rule_id: String },
    #[error("rule {rule_id}: must contain at least one verbatim evidence citation")]
    MissingEvidence { rule_id: String },
    #[error("rule {rule_id}: invalid evidence field `{field}`")]
    InvalidEvidence {
        rule_id: String,
        field: &'static str,
    },
    #[error("rule `{0}` not found")]
    RuleNotFound(String),
    #[error("parameter `{key}` not found on rule `{rule_id}`")]
    ParameterNotFound { rule_id: String, key: String },
    #[error("parameter `{key}` on rule `{rule_id}` is not a valid Decimal")]
    InvalidDecimalParameter { rule_id: String, key: String },
    #[error("parameter `{key}` on rule `{rule_id}` is not a list of Decimals")]
    InvalidDecimalListParameter { rule_id: String, key: String },
    #[error("parameter `{key}` on rule `{rule_id}` is not a boolean")]
    InvalidBoolParameter { rule_id: String, key: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DateRange {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorpusMetadata {
    pub channel: String,
    pub total_videos: u32,
    pub total_hours: String,
    pub date_range: DateRange,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleEvidence {
    pub video_id: String,
    pub published_at: String,
    pub timestamp: String,
    pub video_title: String,
    pub verbatim_quote: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleEvolution {
    pub date: String,
    pub video_id: String,
    pub note: String,
}

/// Strongly typed YAML parameter value (no `f64` permitted).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RuleParamValue {
    Bool(bool),
    Int(i64),
    Text(String),
    List(Vec<RuleParamValue>),
}

impl RuleParamValue {
    pub fn as_decimal(&self) -> Option<Decimal> {
        match self {
            RuleParamValue::Int(i) => Some(Decimal::from(*i)),
            RuleParamValue::Text(s) => Decimal::from_str(s.trim()).ok(),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            RuleParamValue::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_decimal_list(&self) -> Option<Vec<Decimal>> {
        match self {
            RuleParamValue::List(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(item.as_decimal()?);
                }
                Some(out)
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleDefinition {
    pub id: String,
    pub pillar: String,
    pub title: String,
    pub category: String,
    pub enforcement: String,
    pub status: String,
    pub summary: String,
    #[serde(default)]
    pub parameters: BTreeMap<String, RuleParamValue>,
    #[serde(default)]
    pub exceptions: Vec<String>,
    pub sadelestirme_notu: String,
    pub evidence: Vec<RuleEvidence>,
    #[serde(default)]
    pub evolution: Vec<RuleEvolution>,
}

/// Validated canonical rules catalog parsed from `rules/lacin-rules-v1.yaml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleCatalog {
    pub schema_version: String,
    pub source_corpus: CorpusMetadata,
    pub rules: Vec<RuleDefinition>,
}

fn is_valid_mm_ss(ts: &str) -> bool {
    let bytes = ts.as_bytes();
    bytes.len() == 5
        && bytes[0].is_ascii_digit()
        && bytes[1].is_ascii_digit()
        && bytes[2] == b':'
        && bytes[3].is_ascii_digit()
        && bytes[4].is_ascii_digit()
}

impl RuleCatalog {
    /// Parses and strictly validates a YAML rules document (I/O-free).
    pub fn from_yaml_str(yaml_str: &str) -> Result<Self, RulesError> {
        let catalog: Self = serde_yaml::from_str(yaml_str)?;
        catalog.validate()?;
        Ok(catalog)
    }

    pub fn validate(&self) -> Result<(), RulesError> {
        if self.schema_version != "1.0.0" {
            return Err(RulesError::UnsupportedSchemaVersion(
                self.schema_version.clone(),
            ));
        }
        if self.rules.is_empty() {
            return Err(RulesError::EmptyCatalog);
        }

        let mut seen = BTreeSet::new();
        for rule in &self.rules {
            if !seen.insert(rule.id.as_str()) {
                return Err(RulesError::DuplicateRuleId(rule.id.clone()));
            }
            if rule.sadelestirme_notu.trim().is_empty() {
                return Err(RulesError::MissingSimplificationNote {
                    rule_id: rule.id.clone(),
                });
            }
            if rule.evidence.is_empty() {
                return Err(RulesError::MissingEvidence {
                    rule_id: rule.id.clone(),
                });
            }
            for ev in &rule.evidence {
                if ev.video_id.trim().is_empty() {
                    return Err(RulesError::InvalidEvidence {
                        rule_id: rule.id.clone(),
                        field: "video_id",
                    });
                }
                if ev.published_at.trim().is_empty() {
                    return Err(RulesError::InvalidEvidence {
                        rule_id: rule.id.clone(),
                        field: "published_at",
                    });
                }
                if !is_valid_mm_ss(&ev.timestamp) {
                    return Err(RulesError::InvalidEvidence {
                        rule_id: rule.id.clone(),
                        field: "timestamp",
                    });
                }
                if ev.verbatim_quote.trim().is_empty() {
                    return Err(RulesError::InvalidEvidence {
                        rule_id: rule.id.clone(),
                        field: "verbatim_quote",
                    });
                }
            }
        }
        Ok(())
    }

    pub fn get(&self, rule_id: &str) -> Result<&RuleDefinition, RulesError> {
        self.rules
            .iter()
            .find(|r| r.id == rule_id)
            .ok_or_else(|| RulesError::RuleNotFound(rule_id.to_owned()))
    }

    pub fn evidence_refs(&self, rule_id: &str) -> Result<Vec<RuleEvidenceRef>, RulesError> {
        let rule = self.get(rule_id)?;
        Ok(rule
            .evidence
            .iter()
            .map(|e| RuleEvidenceRef {
                rule_id: rule.id.clone(),
                video_id: e.video_id.clone(),
                published_at: e.published_at.clone(),
                timestamp: e.timestamp.clone(),
                verbatim_quote: e.verbatim_quote.clone(),
            })
            .collect())
    }

    pub fn param_decimal(&self, rule_id: &str, key: &str) -> Result<Decimal, RulesError> {
        let rule = self.get(rule_id)?;
        let val = rule
            .parameters
            .get(key)
            .ok_or_else(|| RulesError::ParameterNotFound {
                rule_id: rule_id.to_owned(),
                key: key.to_owned(),
            })?;
        val.as_decimal()
            .ok_or_else(|| RulesError::InvalidDecimalParameter {
                rule_id: rule_id.to_owned(),
                key: key.to_owned(),
            })
    }

    pub fn param_decimal_list(&self, rule_id: &str, key: &str) -> Result<Vec<Decimal>, RulesError> {
        let rule = self.get(rule_id)?;
        let val = rule
            .parameters
            .get(key)
            .ok_or_else(|| RulesError::ParameterNotFound {
                rule_id: rule_id.to_owned(),
                key: key.to_owned(),
            })?;
        val.as_decimal_list()
            .ok_or_else(|| RulesError::InvalidDecimalListParameter {
                rule_id: rule_id.to_owned(),
                key: key.to_owned(),
            })
    }

    pub fn param_bool(&self, rule_id: &str, key: &str) -> Result<bool, RulesError> {
        let rule = self.get(rule_id)?;
        let val = rule
            .parameters
            .get(key)
            .ok_or_else(|| RulesError::ParameterNotFound {
                rule_id: rule_id.to_owned(),
                key: key.to_owned(),
            })?;
        val.as_bool()
            .ok_or_else(|| RulesError::InvalidBoolParameter {
                rule_id: rule_id.to_owned(),
                key: key.to_owned(),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    const CANONICAL_YAML: &str = include_str!("../../../rules/lacin-rules-v1.yaml");

    #[test]
    fn loads_and_validates_canonical_lacin_rules_v1() {
        let res = RuleCatalog::from_yaml_str(CANONICAL_YAML);
        assert!(
            res.is_ok(),
            "canonical YAML failed to validate: {:?}",
            res.err()
        );
        if let Ok(cat) = res {
            assert_eq!(cat.source_corpus.total_videos, 481);
            assert_eq!(cat.rules.len(), 26);
            let inf = cat.param_decimal("R-04-01", "annual_usd_inflation_rate");
            assert_eq!(inf.ok(), Decimal::from_str("0.03").ok());
            let tranches = cat.param_decimal_list("R-06-01", "tranche_ratios_of_initial_qty");
            assert_eq!(tranches.map(|v| v.len()).ok(), Some(4));
            let lev = cat.param_bool("R-01-03", "allow_leverage");
            assert_eq!(lev.ok(), Some(false));
        }
    }

    #[test]
    fn rejects_rule_without_simplification_note() {
        let bad = CANONICAL_YAML.replace("Yok — kaynakta birebir böyle.", "   ");
        let res = RuleCatalog::from_yaml_str(&bad);
        assert!(matches!(
            res,
            Err(RulesError::MissingSimplificationNote { .. })
        ));
    }
}
