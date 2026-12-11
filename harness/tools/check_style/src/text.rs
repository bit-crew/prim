//! Normalización de texto y conteo de palabras.
//!
//! La comparación de palabras se hace sobre el texto normalizado: minúsculas y
//! sin acentos. La normalización conserva la longitud (cada carácter se mapea
//! a uno solo), así los offsets siguen apuntando al texto original y se puede
//! informar el número de línea de cada hallazgo.

/// Convierte el texto a minúsculas y sin acentos, conservando la longitud.
///
/// Los caracteres cuya minúscula ocupa más de un carácter se dejan como
/// estaban, para no romper la alineación de los offsets.
pub fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        let lower: Vec<char> = ch.to_lowercase().collect();
        let ch = if lower.len() == 1 { lower[0] } else { ch };
        out.push(deaccent(ch));
    }
    out
}

/// Quita el acento de un carácter latino habitual.
fn deaccent(ch: char) -> char {
    match ch {
        'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' | 'ø' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        'ý' | 'ÿ' => 'y',
        other => other,
    }
}

/// Cantidad de palabras: secuencias de caracteres alfanuméricos.
pub fn count_words(text: &str) -> usize {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .count()
}

/// Reemplaza por espacios el contenido de los bloques de código y de las filas
/// de tabla, conservando la cantidad de líneas y la longitud.
///
/// Así la prosa que se revisa es solo la prosa: una tabla con celdas largas no
/// cuenta como una frase gigante, y el código no cuenta como texto.
pub fn mask_non_prose(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_code = false;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        let is_fence = trimmed.starts_with("```") || trimmed.starts_with("~~~");
        if is_fence {
            in_code = !in_code;
            out.push_str(&blank(line));
            continue;
        }
        if in_code || trimmed.starts_with('|') {
            out.push_str(&blank(line));
            continue;
        }
        out.push_str(line);
    }
    out
}

/// Sustituye el contenido de una línea por espacios, dejando el salto de línea.
fn blank(line: &str) -> String {
    line.chars()
        .map(|c| if c == '\n' { '\n' } else { ' ' })
        .collect()
}

/// Número de línea (desde 1) del offset dado.
pub fn line_of(text: &str, offset: usize) -> usize {
    text[..offset.min(text.len())].matches('\n').count() + 1
}

/// Primera línea del texto, sin el salto final.
pub fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_lowercases_and_strips_accents() {
        assert_eq!(normalize("Érase una vez, Añil"), "erase una vez, anil");
    }

    #[test]
    fn normalize_keeps_the_length() {
        for text in ["Añil", "Érase", "naïve", "Ökonomie"] {
            assert_eq!(normalize(text).chars().count(), text.chars().count());
        }
    }

    #[test]
    fn counts_words() {
        assert_eq!(count_words("hola mundo"), 2);
        assert_eq!(count_words("uno, dos; tres"), 3);
        assert_eq!(count_words("   "), 0);
    }

    #[test]
    fn masks_code_blocks_and_table_rows() {
        let text = "texto\n```rust\nlet x = 1;\n```\n| a | b |\nfin\n";
        let masked = mask_non_prose(text);
        assert!(masked.contains("texto"));
        assert!(!masked.contains("let x"));
        assert!(!masked.contains("| a |"));
        assert!(masked.contains("fin"));
        assert_eq!(masked.lines().count(), text.lines().count());
    }

    #[test]
    fn finds_the_line_of_an_offset() {
        let text = "uno\ndos\ntres";
        assert_eq!(line_of(text, 0), 1);
        assert_eq!(line_of(text, 4), 2);
        assert_eq!(line_of(text, 8), 3);
    }

    #[test]
    fn reads_the_first_line() {
        assert_eq!(first_line("hola\nmundo"), "hola");
        assert_eq!(first_line(""), "");
    }
}
