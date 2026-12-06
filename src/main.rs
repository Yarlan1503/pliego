#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod compression;
mod engine;
mod ocr;
mod resize;
mod save;
mod ui;

#[cfg(test)]
mod tests;

fn main() -> eframe::Result {
    let arg = std::env::args_os().nth(1);
    if arg
        .as_deref()
        .is_some_and(|arg| arg == "--version" || arg == "-V")
    {
        println!("Pliego {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if arg
        .as_deref()
        .is_some_and(|arg| arg == "--verificar-motores")
    {
        let check = || -> Result<Vec<String>, String> {
            let motor = engine::pdfium()?;
            motor.create_new_pdf().map_err(|e| format!("PDFium: {e}"))?;
            let langs = ocr::available_languages()?;
            if !langs.iter().any(|a| a == "spa") || !langs.iter().any(|a| a == "eng") {
                return Err(format!("Faltan los idiomas español o inglés: {langs:?}"));
            }
            Ok(langs)
        };
        match check() {
            Ok(langs) => {
                println!("PDFium: listo. OCR: {}.", langs.join(", "));
                return Ok(());
            }
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
    }
    ui::launch()
}
