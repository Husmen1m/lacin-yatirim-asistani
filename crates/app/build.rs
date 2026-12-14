use std::fs;
use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=../../web/dist");
    println!("cargo:rerun-if-changed=../../web/dist/index.html");

    let dist_dir = Path::new("../../web/dist");
    if !dist_dir.exists() {
        println!(
            "cargo:warning=web/dist bulunamadı; placeholder index.html oluşturuluyor. Gerçek Web Kokpit için `cd web && npm ci && npm run build` çalıştırın."
        );
        if fs::create_dir_all(dist_dir).is_ok() {
            let placeholder = "<!doctype html><html lang=\"tr\"><head><meta charset=\"utf-8\"><title>Laçin Yatırım Asistanı</title></head><body style=\"font-family:system-ui;padding:2rem;background:#0b0f17;color:#e2e8f0;\"><h1>Web Arayüzü Derlenmemiş</h1><p>Tam arayüzü gömmek için proje kökünde şu komutu çalıştırıp yeniden derleyin:</p><pre>cd web &amp;&amp; npm ci &amp;&amp; npm run build</pre></body></html>";
            let _ = fs::write(dist_dir.join("index.html"), placeholder);
        }
    }
}
