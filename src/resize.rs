//! Ajuste vectorial de la zona visible; nunca se importan ni rasterizan páginas.
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};
use std::{collections::HashSet, fmt::Display, fs, io::Write, path::Path, sync::Arc};

type R<T> = Result<T, String>;
fn err(e: impl Display) -> String {
    e.to_string()
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Size([u32; 2]);
impl Size {
    pub(crate) fn from_micrometers(width: u32, height: u32) -> R<Self> {
        if [width, height]
            .into_iter()
            .all(|v| (10_000..=2_000_000).contains(&v))
        {
            Ok(Self([width, height]))
        } else {
            Err("Cada lado debe medir entre 10 y 2000 mm.".into())
        }
    }
    pub(crate) fn micrometers(self) -> [u32; 2] {
        self.0
    }
    pub(crate) fn from_mm_text(width: &str, height: &str) -> R<Self> {
        fn parse(s: &str) -> Option<u32> {
            let s = s.trim();
            let (int, frac) = s.split_once([',', '.']).unwrap_or((s, ""));
            if int.is_empty()
                || !int.bytes().chain(frac.bytes()).all(|b| b.is_ascii_digit())
                || frac.len() > 3
            {
                return None;
            }
            int.parse::<u32>()
                .ok()?
                .checked_mul(1000)?
                .checked_add(format!("{frac:0<3}").parse().ok()?)
        }
        let msg = "Escribe las medidas en mm (entre 10 y 2000, con hasta tres decimales).";
        Self::from_micrometers(parse(width).ok_or(msg)?, parse(height).ok_or(msg)?)
    }
}
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Orientation {
    Preserve,
    Portrait,
    Landscape,
    Exact,
}
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Request {
    pub size: Size,
    pub orientation: Orientation,
}
#[derive(Debug)]
pub(crate) struct Fit {
    pub source: [f64; 2],
    pub target: [f64; 2],
    pub content: [f64; 2],
}
#[derive(Clone, Debug, PartialEq)]
struct Page {
    id: ObjectId,
    crop: [f64; 4],
    rotate: i64,
    contents: Vec<ObjectId>,
}
// Se construye sólo con números finitos (ver rect()).
impl Eq for Page {}
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Inspection {
    bytes: Arc<[u8]>,
    pages: Arc<[Page]>,
}
impl std::fmt::Debug for Inspection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Inspection")
            .field("pages", &self.pages.len())
            .finish_non_exhaustive()
    }
}
impl Inspection {
    pub(crate) fn matches_bytes(&self, bytes: &[u8]) -> bool {
        self.source_bytes() == bytes
    }
    pub(crate) fn source_bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub(crate) fn len(&self) -> usize {
        self.pages.len()
    }
    pub(crate) fn fit(&self, index: usize, request: Request) -> R<Fit> {
        let page = self.pages.get(index).ok_or("La página no existe.")?;
        let [l, b, r, t] = page.crop;
        let mut source = [r - l, t - b];
        if page.rotate % 180 != 0 {
            source.swap(0, 1)
        }
        let mut target = request
            .size
            .micrometers()
            .map(|v| f64::from(v) * 72. / 25400.);
        let landscape = match request.orientation {
            Orientation::Preserve => source[0] > source[1],
            Orientation::Portrait => false,
            Orientation::Landscape => true,
            Orientation::Exact => target[0] > target[1],
        };
        if (target[0] > target[1]) != landscape {
            target.swap(0, 1)
        }
        let scale = (target[0] / source[0]).min(target[1] / source[1]);
        Ok(Fit {
            source,
            target,
            content: source.map(|n| n * scale),
        })
    }
}
fn resolved<'a>(doc: &'a Document, obj: &'a Object) -> R<&'a Object> {
    doc.dereference(obj).map(|(_, o)| o).map_err(err)
}
fn num(doc: &Document, o: &Object) -> R<f64> {
    match resolved(doc, o)? {
        Object::Integer(i) => Ok(*i as f64),
        Object::Real(f) => Ok(*f),
        _ => Err("Se esperaba un número PDF.".into()),
    }
}
fn rect(doc: &Document, o: &Object) -> R<[f64; 4]> {
    let a = resolved(doc, o)?.as_array().map_err(err)?;
    let [l, b, r, t] = a.as_slice() else {
        return Err("Caja PDF sin cuatro coordenadas.".into());
    };
    let a = [num(doc, l)?, num(doc, b)?, num(doc, r)?, num(doc, t)?];
    if !a.iter().all(|v| v.is_finite() && v.abs() <= 1_000_000.) || a[2] <= a[0] || a[3] <= a[1] {
        return Err("Caja PDF inválida o fuera del intervalo seguro.".into());
    }
    Ok(a)
}
fn contents(doc: &Document, d: &Dictionary) -> R<Vec<ObjectId>> {
    let Ok(o) = d.get(b"Contents") else {
        return Ok(vec![]);
    };
    let (id, o) = doc.dereference(o).map_err(err)?;
    match o {
        Object::Null => Ok(vec![]),
        Object::Stream(_) => Ok(vec![id.ok_or("Flujo de contenido directo no admitido.")?]),
        Object::Array(a) => a
            .iter()
            .map(|o| {
                let (id, s) = doc.dereference(o).map_err(err)?;
                s.as_stream().map_err(err)?;
                id.ok_or("Flujo de contenido directo no admitido.".into())
            })
            .collect(),
        _ => Err("Estructura de contenido PDF no admitida.".into()),
    }
}
// An unmatched Q can pop our clipping path. Never trust the wrappers alone.
fn validate_program(doc: &Document, ids: &[ObjectId]) -> R<()> {
    const LIMIT: usize = 16 * 1024 * 1024;
    let mut program = Vec::new();
    for id in ids {
        let stream = doc
            .get_object(*id)
            .and_then(Object::as_stream)
            .map_err(err)?;
        if stream.dict.has(b"F") {
            return Err("Flujo de contenido externo no admitido.".into());
        }
        if stream.dict.has(b"Filter") {
            stream.filters().map_err(err)?;
        }
        let remain = LIMIT
            .checked_sub(program.len() + 1)
            .ok_or("Contenido vectorial demasiado grande para verificarlo.")?;
        let data = stream
            .get_plain_content_with_limit(remain)
            .map_err(|e| format!("No se pudo verificar el flujo de contenido: {e}"))?;
        program.extend(data);
        program.push(b'\n');
    }
    let ops = lopdf::content::Content::decode_strict(&program)
        .map_err(|e| format!("No se pudo verificar el contenido gráfico de la página: {e}"))?;
    let mut depth = 0i32;
    for op in ops.operations {
        match op.operator.as_str() {
            "q" => depth += 1,
            "Q" => {
                depth -= 1;
                if depth < 0 {
                    break;
                }
            }
            _ => (),
        }
    }
    if depth != 0 {
        return Err("Estado gráfico q/Q desequilibrado; no se puede garantizar el recorte.".into());
    }
    Ok(())
}
#[derive(Clone, Copy, Default)]
struct Inherited {
    media: Option<[f64; 4]>,
    crop: Option<[f64; 4]>,
    rotate: i64,
}
fn walk(
    doc: &Document,
    id: ObjectId,
    parent: Option<ObjectId>,
    mut g: Inherited,
    seen: &mut HashSet<ObjectId>,
    out: &mut Vec<Page>,
    depth: usize,
) -> R<()> {
    if depth > 128 || !seen.insert(id) {
        return Err("Árbol de páginas cíclico, duplicado o demasiado profundo.".into());
    }
    let d = doc.get_dictionary(id).map_err(err)?;
    if let Some(p) = parent
        && d.get(b"Parent")
            .and_then(Object::as_reference)
            .map_err(err)?
            != p
    {
        return Err("Referencia Parent inconsistente.".into());
    }
    for key in [
        b"ArtBox".as_slice(),
        b"BleedBox",
        b"TrimBox",
        b"BoxColorInfo",
        b"VP",
        b"Measure",
        b"B",
        b"PresSteps",
        b"SeparationInfo",
        b"PieceInfo",
    ] {
        if d.has(key) {
            return Err(format!(
                "No se puede cambiar el tamaño con /{} sin alterar su geometría.",
                String::from_utf8_lossy(key)
            ));
        }
    }
    if let Ok(o) = d.get(b"UserUnit")
        && num(doc, o)? != 1.
    {
        return Err("No se admite /UserUnit distinto de 1; no se puede garantizar la escala física en la vista previa.".into());
    }
    if let Ok(o) = d.get(b"MediaBox") {
        g.media = Some(rect(doc, o)?)
    }
    if let Ok(o) = d.get(b"CropBox") {
        g.crop = Some(rect(doc, o)?)
    }
    if let Ok(o) = d.get(b"Rotate") {
        let n = resolved(doc, o)?.as_i64().map_err(err)?;
        if n % 90 != 0 {
            return Err("Rotación PDF no múltiplo de 90°.".into());
        }
        g.rotate = n.rem_euclid(360)
    }
    match d.get(b"Type").and_then(Object::as_name).map_err(err)? {
        b"Pages" => {
            let count = resolved(doc, d.get(b"Count").map_err(err)?)?
                .as_i64()
                .map_err(err)?;
            let start = out.len();
            for kid in resolved(doc, d.get(b"Kids").map_err(err)?)?
                .as_array()
                .map_err(err)?
            {
                walk(
                    doc,
                    kid.as_reference().map_err(err)?,
                    Some(id),
                    g,
                    seen,
                    out,
                    depth + 1,
                )?
            }
            if count != (out.len() - start) as i64 {
                return Err("Conteo inconsistente en el árbol de páginas.".into());
            }
        }
        b"Page" if parent.is_some() => {
            let m = g
                .media
                .ok_or("Falta MediaBox en la página y sus ancestros.")?;
            let c = g.crop.unwrap_or(m);
            let crop = [
                m[0].max(c[0]),
                m[1].max(c[1]),
                m[2].min(c[2]),
                m[3].min(c[3]),
            ];
            if crop[2] - crop[0] < 0.01 || crop[3] - crop[1] < 0.01 {
                return Err("La página visible es vacía o demasiado pequeña.".into());
            }
            out.push(Page {
                id,
                crop,
                rotate: g.rotate,
                contents: contents(doc, d)?,
            });
        }
        _ => return Err("Tipo no válido en el árbol de páginas.".into()),
    }
    Ok(())
}
fn reject_paint_patterns(doc: &Document) -> R<()> {
    // PDF patterns have their own matrix relative to the page's default user
    // space. Wrapping the page in `cm` moves shapes but can leave the pattern's
    // scale or phase behind. Reject it instead of showing a false preview.
    let mut objects = Vec::new();
    for root in doc.objects.values() {
        objects.push(root);
        while let Some(object) = objects.pop() {
            let dictionary = match object {
                Object::Dictionary(dict) => dict,
                Object::Stream(stream) => &stream.dict,
                Object::Array(items) => {
                    objects.extend(items);
                    continue;
                }
                _ => continue, // All indirect objects are already in the outer loop.
            };
            if dictionary.has(b"PatternType") {
                return Err("Este PDF usa patrones de relleno. Pliego no puede ajustar la hoja sin cambiar su apariencia.".into());
            }
            objects.extend(dictionary.iter().map(|(_, value)| value));
        }
    }
    Ok(())
}

fn pages(doc: &Document) -> R<Vec<Page>> {
    crate::engine::check_editable_doc(doc)?;
    reject_paint_patterns(doc)?;
    let catalog = doc.catalog().map_err(err)?;
    if catalog
        .get(b"Type")
        .and_then(Object::as_name)
        .map_err(err)?
        != b"Catalog"
    {
        return Err("Catálogo PDF inválido.".into());
    }
    let root = catalog
        .get(b"Pages")
        .and_then(Object::as_reference)
        .map_err(err)?;
    let mut result = Vec::new();
    walk(
        doc,
        root,
        None,
        Inherited::default(),
        &mut HashSet::new(),
        &mut result,
        0,
    )?;
    if result.is_empty() {
        return Err("El PDF no tiene páginas.".into());
    }
    Ok(result)
}
fn load(bytes: &[u8]) -> R<Document> {
    Document::load_mem(bytes)
        .map_err(|e| format!("No se pudo leer el PDF; puede estar protegido o dañado: {e}"))
}
pub(crate) fn inspect(path: &Path) -> R<Inspection> {
    let bytes: Arc<[u8]> = fs::read(path).map_err(err)?.into();
    let doc = load(&bytes)?;
    let pages = pages(&doc)?;
    let mut checked = HashSet::new();
    for (i, p) in pages.iter().enumerate() {
        if checked.insert(p.contents.as_slice()) {
            validate_program(&doc, &p.contents).map_err(|e| format!("Página {}: {e}", i + 1))?
        }
    }
    Ok(Inspection {
        pages: pages.into(),
        bytes,
    })
}
fn stream(doc: &mut Document, data: Vec<u8>) -> ObjectId {
    doc.add_object(Stream::new(Dictionary::new(), data))
}
fn transform(page: &Page, fit: &Fit) -> [f64; 6] {
    let [l, b, r, t] = page.crop;
    let s = fit.content[0] / fit.source[0];
    let [x, y] = std::array::from_fn(|i| (fit.target[i] - fit.content[i]) / 2.);
    // PDF /Rotate is clockwise in the displayed page (default PDF y-axis points up).
    match page.rotate {
        0 => [s, 0., 0., s, x - s * l, y - s * b],
        90 => [0., -s, s, 0., x - s * b, y + s * r],
        180 => [-s, 0., 0., -s, x + s * r, y + s * t],
        270 => [0., s, -s, 0., x + s * t, y - s * l],
        _ => unreachable!(),
    }
}
fn prefix(page: &Page, matrix: [f64; 6]) -> Vec<u8> {
    let [l, b, r, t] = page.crop;
    let [a, bm, c, d, e, f] = matrix;
    let w = r - l;
    let h = t - b;
    format!("q\n{a:.12} {bm:.12} {c:.12} {d:.12} {e:.12} {f:.12} cm\n{l:.12} {b:.12} {w:.12} {h:.12} re W n\n").into_bytes()
}
fn map_points(doc: &Document, value: &Object, [a, b, c, d, e, f]: [f64; 6]) -> R<Vec<Object>> {
    let values = resolved(doc, value)?.as_array().map_err(err)?;
    let (pairs, remainder) = values.as_chunks::<2>();
    if !remainder.is_empty() {
        return Err("La anotación tiene coordenadas incompletas.".into());
    }
    let mut out = Vec::with_capacity(values.len());
    for [x, y] in pairs {
        let (x, y) = (num(doc, x)?, num(doc, y)?);
        let point = [a * x + c * y + e, b * x + d * y + f];
        if !point.into_iter().all(f64::is_finite) {
            return Err("La anotación tiene coordenadas no válidas.".into());
        }
        out.extend(point.map(Object::Real));
    }
    Ok(out)
}

// Annotations don't inherit the page content's cm operator. Keep indirect
// references intact so links to the AcroForm field tree still resolve.
fn move_annotations(
    doc: &mut Document,
    page: ObjectId,
    matrix: [f64; 6],
    moved: &mut HashSet<ObjectId>,
) -> R<()> {
    let Ok(value) = doc.get_dictionary(page).map_err(err)?.get(b"Annots") else {
        return Ok(());
    };
    let annotations = match resolved(doc, value)? {
        Object::Null => return Ok(()),
        obj => obj.as_array().map_err(err)?.clone(),
    };
    let mut updated = Vec::with_capacity(annotations.len());
    for value in annotations {
        let (id, object) = doc.dereference(&value).map_err(err)?;
        if matches!(object, Object::Null) {
            continue;
        }
        if id.is_some_and(|id| !moved.insert(id)) {
            return Err("Una anotación tiene más de una referencia en el documento y no se puede recolocar sin ambigüedad.".into());
        }
        let mut annotation = object.as_dict().map_err(err)?.clone();
        for key in [b"Rect".as_slice(), b"QuadPoints", b"Vertices", b"L", b"CL"] {
            if let Ok(value) = annotation.get(key) {
                let value = resolved(doc, value)?;
                if matches!(value, Object::Null) {
                    continue;
                }
                let mut coords = map_points(doc, value, matrix)?;
                if key == b"Rect" {
                    let [
                        Object::Real(x),
                        Object::Real(y),
                        Object::Real(u),
                        Object::Real(v),
                    ] = coords.as_slice()
                    else {
                        return Err("La anotación no tiene un rectángulo válido.".into());
                    };
                    coords = [x.min(*u), y.min(*v), x.max(*u), y.max(*v)]
                        .map(Object::Real)
                        .to_vec();
                }
                annotation.set(key, coords);
            }
        }
        if let Ok(ink) = annotation.get(b"InkList") {
            let ink = resolved(doc, ink)?;
            if !matches!(ink, Object::Null) {
                let strokes = ink
                    .as_array()
                    .map_err(err)?
                    .iter()
                    .map(|stroke| map_points(doc, stroke, matrix).map(Object::Array))
                    .collect::<R<Vec<_>>>()?;
                annotation.set("InkList", strokes);
            }
        }
        if let Some(id) = id {
            doc.objects.insert(id, Object::Dictionary(annotation));
            updated.push(value);
        } else {
            updated.push(Object::Dictionary(annotation));
        }
    }
    doc.get_dictionary_mut(page)
        .map_err(err)?
        .set("Annots", updated);
    Ok(())
}

pub(crate) fn resize(
    input: &Path,
    output: &Path,
    expected: &Inspection,
    request: Request,
) -> R<()> {
    if input == output
        || input
            .canonicalize()
            .ok()
            .zip(output.canonicalize().ok())
            .is_some_and(|(a, b)| a == b)
    {
        return Err("La salida no puede ser el original.".into());
    }
    let bytes = fs::read(input).map_err(err)?;
    if !expected.matches_bytes(&bytes) {
        return Err("El PDF de origen cambió desde la revisión. Vuelve a abrirlo.".into());
    }
    let mut doc = load(&bytes)?;
    drop(bytes);
    let end = stream(&mut doc, b"\nQ\n".to_vec());
    let mut moved = HashSet::new();
    for (i, page) in expected.pages.iter().enumerate() {
        let fit = expected.fit(i, request)?;
        let matrix = transform(page, &fit);
        move_annotations(&mut doc, page.id, matrix, &mut moved)
            .map_err(|e| format!("Página {}: {e}", i + 1))?;
        let begin = stream(&mut doc, prefix(page, matrix));
        let refs = std::iter::once(begin)
            .chain(page.contents.iter().copied())
            .chain(std::iter::once(end))
            .map(Object::Reference)
            .collect::<Vec<_>>();
        let bounds = Object::Array(vec![
            0.into(),
            0.into(),
            Object::Real(fit.target[0]),
            Object::Real(fit.target[1]),
        ]);
        let p = doc.get_dictionary_mut(page.id).map_err(err)?;
        p.set("Contents", refs);
        p.set("MediaBox", bounds.clone());
        p.set("CropBox", bounds);
        p.set("Rotate", 0);
    }
    // Open without truncating: a hard link to a source (also on Windows) or any
    // occupied nonempty file cannot be destroyed by accidental direct callers.
    let mut stage = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(output)
        .map_err(err)?;
    let meta = stage.metadata().map_err(err)?;
    if !meta.is_file() || meta.len() != 0 {
        return Err("La salida debe ser un archivo temporal vacío, distinto del original.".into());
    }
    doc.save_to(&mut stage).map_err(err)?;
    stage.flush().map_err(err)?;
    drop(stage);
    drop(doc);
    let saved = Document::load(output).map_err(err)?;
    let actual = pages(&saved)?;
    if actual.len() != expected.len() {
        return Err("Cambió el número de páginas en la copia.".into());
    }
    for (i, page) in actual.iter().enumerate() {
        let target = expected.fit(i, request)?.target;
        let dict = saved.get_dictionary(page.id).map_err(err)?;
        let media = rect(&saved, dict.get(b"MediaBox").map_err(err)?)?;
        let crop = rect(&saved, dict.get(b"CropBox").map_err(err)?)?;
        if media != page.crop
            || crop != page.crop
            || page.id != expected.pages[i].id
            || page.rotate != 0
            || page.crop[0] != 0.
            || page.crop[1] != 0.
            || (page.crop[2] - target[0]).abs() > 0.001
            || (page.crop[3] - target[1]).abs() > 0.001
        {
            return Err(format!(
                "La geometría de la página {} no coincide al reabrir la copia.",
                i + 1
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::dictionary;
    fn request(o: Orientation) -> Request {
        Request {
            size: Size::from_mm_text("50,8", "25.4").unwrap(),
            orientation: o,
        }
    }
    fn square() -> Request {
        Request {
            size: Size::from_mm_text("50.8", "50.8").unwrap(),
            orientation: Orientation::Exact,
        }
    }
    fn fixture() -> (Document, ObjectId, ObjectId) {
        let mut d = Document::with_version("1.6");
        let root = d.new_object_id();
        let font =
            d.add_object(dictionary! {"Type"=>"Font","Subtype"=>"Type1","BaseFont"=>"Helvetica"});
        let resources = d.add_object(dictionary! {"Font"=>dictionary!{"F1"=>font}});
        let cmd = stream(
            &mut d,
            b"q 1 0 0 rg -30 -20 220 160 re f 0 0 1 rg 20 30 72 36 re f 0 1 0 rg 22 32 16 8 re f\n"
                .to_vec(),
        );
        let text = stream(
            &mut d,
            b"0 0 0 rg BT /F1 8 Tf 39 48 Td (Pliego) Tj ET Q\n".to_vec(),
        );
        let arr = d.add_object(vec![cmd.into(), text.into()]);
        let mut kids = Vec::new();
        for (i, rot) in [0, 90, 180, 270, 0].into_iter().enumerate() {
            let mut p = dictionary! {"Type"=>"Page","Parent"=>root};
            if rot != 90 {
                p.set("Rotate", rot)
            }
            if i < 4 {
                p.set("Contents", arr)
            }
            kids.push(Object::Reference(d.add_object(p)))
        }
        let x0 = d.add_object(Object::Integer(20));
        let crop = d.add_object(vec![x0.into(), 30.into(), 92.into(), 66.into()]);
        d.objects.insert(root,dictionary!{"Type"=>"Pages","Kids"=>kids,"Count"=>5,"MediaBox"=>vec![(-30).into(),(-20).into(),190.into(),140.into()],"CropBox"=>crop,"Resources"=>resources,"Rotate"=>90}.into());
        let cat = d.add_object(dictionary! {"Type"=>"Catalog","Pages"=>root});
        d.trailer.set("Root", cat);
        (d, root, cmd)
    }
    #[test]
    fn size_text_orientation_and_fit() {
        assert_eq!(
            Size::from_mm_text(" 215,900 ", "279.4")
                .unwrap()
                .micrometers(),
            [215900, 279400]
        );
        for bad in [
            "9.999", "2000.001", "0", "-10", "NaN", "1e3", "25.1234", "25,4.2",
        ] {
            assert!(Size::from_mm_text(bad, "210").is_err(), "{bad}")
        }
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src.pdf");
        fixture().0.save(&src).unwrap();
        let v = inspect(&src).unwrap();
        assert_eq!(v.len(), 5);
        for (i, source) in [[72., 36.], [36., 72.], [72., 36.], [36., 72.]]
            .into_iter()
            .enumerate()
        {
            let f = v.fit(i, request(Orientation::Preserve)).unwrap();
            assert_eq!(f.source, source);
            assert_eq!(f.target, source.map(|v| 2. * v));
            assert_eq!(f.content, f.target);
            assert_eq!(
                v.fit(i, request(Orientation::Portrait)).unwrap().target,
                [72., 144.]
            );
            assert_eq!(
                v.fit(i, request(Orientation::Landscape)).unwrap().target,
                [144., 72.]
            );
            assert_eq!(
                v.fit(i, request(Orientation::Exact)).unwrap().target,
                [144., 72.]
            )
        }
        assert!(v.fit(5, square()).is_err());
    }
    #[test]
    fn empty_shared_streams_and_catalog_survive_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src.pdf");
        let out = dir.path().join("stage");
        fs::File::create(&out).unwrap();
        let (mut d, _, _) = fixture();
        d.save(&src).unwrap();
        let v = inspect(&src).unwrap();
        resize(&src, &out, &v, request(Orientation::Preserve)).unwrap();
        let saved = Document::load(out).unwrap();
        assert_eq!(d.catalog().unwrap(), saved.catalog().unwrap());
        for (i, p) in v.pages.iter().enumerate() {
            let actual = saved.get_dictionary(p.id).unwrap();
            let ids = contents(&saved, actual).unwrap();
            assert_eq!(&ids[1..ids.len() - 1], p.contents.as_slice());
            for id in &p.contents {
                assert_eq!(saved.get_object(*id).unwrap(), d.get_object(*id).unwrap())
            }
            assert_eq!(
                rect(&saved, actual.get(b"MediaBox").unwrap()).unwrap()[2..],
                v.fit(i, request(Orientation::Preserve)).unwrap().target
            )
        }
        assert_eq!(fs::read(src).unwrap(), v.source_bytes());
    }
    #[test]
    fn resize_moves_links_and_form_fields_on_a_rotated_cropped_page() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("form.pdf");
        let out = dir.path().join("adjusted.pdf");
        let (mut doc, _, _) = fixture();
        let page = doc.get_pages()[&2];
        let widget = doc.add_object(dictionary! {
            "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx", "P" => page,
            "T" => Object::string_literal("nombre"), "V" => Object::string_literal("Ada"),
            "Rect" => vec![22.into(), 32.into(), 38.into(), 40.into()],
        });
        let link = doc.add_object(dictionary! {
            "Type" => "Annot", "Subtype" => "Link", "Dest" => vec![Object::Reference(page), Object::Name(b"Fit".to_vec())],
            "Rect" => vec![22.into(), 32.into(), 38.into(), 40.into()],
            "QuadPoints" => vec![22.into(), 40.into(), 38.into(), 40.into(), 22.into(), 32.into(), 38.into(), 32.into()],
        });
        doc.get_dictionary_mut(page).unwrap().set(
            "Annots",
            vec![Object::Reference(widget), Object::Reference(link)],
        );
        doc.catalog_mut().unwrap().set(
            "AcroForm",
            dictionary! {"Fields" => vec![Object::Reference(widget)]},
        );
        doc.save(&src).unwrap();
        let original = fs::read(&src).unwrap();
        let inspection = inspect(&src).unwrap();
        crate::save::pdf_copy(std::slice::from_ref(&src), &out, |tmp| {
            resize(&src, tmp, &inspection, square())
        })
        .unwrap();
        let saved = Document::load(&out).unwrap();
        assert_eq!(
            saved.catalog().unwrap().get(b"AcroForm").unwrap(),
            doc.catalog().unwrap().get(b"AcroForm").unwrap()
        );
        for id in [widget, link] {
            let annot = saved.get_dictionary(id).unwrap();
            assert_eq!(
                rect(&saved, annot.get(b"Rect").unwrap()).unwrap(),
                [40., 108., 56., 140.]
            );
        }
        assert_eq!(
            saved
                .get_dictionary(widget)
                .unwrap()
                .get(b"V")
                .unwrap()
                .as_str()
                .unwrap(),
            b"Ada"
        );
        assert_eq!(
            saved.get_dictionary(link).unwrap().get(b"Dest").unwrap(),
            doc.get_dictionary(link).unwrap().get(b"Dest").unwrap()
        );
        assert_eq!(
            saved
                .get_dictionary(link)
                .unwrap()
                .get(b"QuadPoints")
                .unwrap()
                .as_array()
                .unwrap(),
            &[56., 140., 56., 108., 40., 140., 40., 108.].map(Object::Real)
        );
        assert_eq!(fs::read(src).unwrap(), original);
    }

    #[test]
    fn protected_structures_and_broken_clip_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src.pdf");
        for (key, value, msg) in [
            ("UserUnit", 2.into(), "UserUnit"),
            ("TrimBox", Object::Null, "TrimBox"),
            ("Count", 8.into(), "Conteo"),
            ("Rotate", 30.into(), "Rotación"),
            ("CropBox", Object::Array(vec![1.into()]), "coordenadas"),
        ] {
            let (mut d, root, _) = fixture();
            d.get_dictionary_mut(root).unwrap().set(key, value);
            d.save(&src).unwrap();
            let e = inspect(&src).unwrap_err();
            assert!(e.contains(msg), "{key}: {e}")
        }
        let (mut d, _, cmd) = fixture();
        d.get_object_mut(cmd)
            .unwrap()
            .as_stream_mut()
            .unwrap()
            .set_content(b"Q q q\n".to_vec());
        d.save(&src).unwrap();
        assert!(inspect(&src).unwrap_err().contains("q/Q"));
        let (mut d, _, _) = fixture();
        let id = Object::string_literal("fixture");
        d.trailer.set("ID", vec![id.clone(), id]);
        let state = lopdf::EncryptionState::try_from(lopdf::EncryptionVersion::V1 {
            document: &d,
            owner_password: "owner",
            user_password: "",
            permissions: lopdf::Permissions::PRINTABLE,
        })
        .unwrap();
        d.encrypt(&state).unwrap();
        d.save(&src).unwrap();
        assert!(inspect(&src).unwrap_err().contains("cifrados"));
    }
    #[test]
    fn rejects_vector_tiling_patterns_before_promising_a_preview() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("patron.pdf");
        let (mut pdf, root, content) = fixture();
        let stripes = pdf.add_object(Stream::new(dictionary! {
            "Type" => "Pattern", "PatternType" => 1, "PaintType" => 1, "TilingType" => 1,
            "BBox" => vec![0.into(), 0.into(), 10.into(), 10.into()], "XStep" => 10, "YStep" => 10,
            "Resources" => Dictionary::new(),
        }, b"0 0 0 rg 0 0 5 10 re f\n".to_vec()));
        let resources = pdf
            .get_dictionary(root)
            .unwrap()
            .get(b"Resources")
            .unwrap()
            .as_reference()
            .unwrap();
        pdf.get_dictionary_mut(resources)
            .unwrap()
            .set("Pattern", dictionary! {"Stripes" => stripes});
        pdf.get_object_mut(content)
            .unwrap()
            .as_stream_mut()
            .unwrap()
            .set_content(b"q /Pattern cs /Stripes scn 20 30 72 36 re f\n".to_vec());
        pdf.save(&src).unwrap();
        let error = inspect(&src)
            .expect_err("escalar solo con cm alteraría la frecuencia visible de las franjas");
        assert!(error.contains("patrones"), "{error}");
    }

    #[test]
    fn stale_same_length_and_aliases_cannot_modify_source() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src.pdf");
        let out = dir.path().join("stage");
        fixture().0.save(&src).unwrap();
        let v = inspect(&src).unwrap();
        let mut bytes = v.source_bytes().to_vec();
        assert!(resize(&src, &src, &v, square()).is_err());
        fs::hard_link(&src, &out).unwrap();
        assert!(resize(&src, &out, &v, square()).is_err());
        assert_eq!(fs::read(&src).unwrap(), bytes);
        fs::remove_file(&out).unwrap();
        let mtime = fs::metadata(&src).unwrap().modified().unwrap();
        let at = bytes.windows(6).position(|w| w == b"Pliego").unwrap();
        bytes[at] = b'X';
        fs::write(&src, &bytes).unwrap();
        fs::File::options()
            .write(true)
            .open(&src)
            .unwrap()
            .set_modified(mtime)
            .unwrap();
        assert!(
            resize(&src, &out, &v, square())
                .unwrap_err()
                .contains("cambió")
        );
        assert!(!out.exists());
        assert_eq!(fs::read(src).unwrap(), bytes);
    }
    #[test]
    #[ignore = "requiere el motor PDFium real"]
    fn real_pdfium_four_rotations_match_original_pixels_crop_and_text() {
        use pdfium_render::prelude::*;
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src.pdf");
        let out = dir.path().join("stage");
        fixture().0.save(&src).unwrap();
        let v = inspect(&src).unwrap();
        resize(&src, &out, &v, square()).unwrap();
        let pdf = crate::engine::pdfium().unwrap();
        let before = pdf.load_pdf_from_file(&src, None).unwrap();
        let after = pdf.load_pdf_from_file(&out, None).unwrap();
        assert_eq!(before.pages().len(), after.pages().len());
        let render = |p: &PdfPage<'_>, w, h| {
            p.render_with_config(&PdfRenderConfig::new().set_fixed_size(w, h))
                .unwrap()
                .as_image()
                .unwrap()
                .to_rgb8()
        };
        for i in 0..4 {
            let a = before.pages().get(i).unwrap();
            let b = after.pages().get(i).unwrap();
            assert_eq!([b.width().value, b.height().value], [144., 144.]);
            let selectable = |p: &PdfPage<'_>| {
                p.text()
                    .unwrap()
                    .chars()
                    .iter()
                    .filter_map(|c| c.unicode_char())
                    .collect::<String>()
            };
            assert_eq!(selectable(&a), "Pliego");
            assert_eq!(selectable(&b), selectable(&a));
            assert!(b.text().unwrap().all().contains("Pliego"));
            let w = (2. * a.width().value) as i32;
            let h = (2. * a.height().value) as i32;
            let orig = render(&a, w, h);
            let actual = render(&b, 144, 144);
            let dx = (144 - w as u32) / 2;
            let dy = (144 - h as u32) / 2;
            let mut different = 0;
            let mut green = 0;
            for (x, y, pixel) in actual.enumerate_pixels() {
                let rgb = pixel.0;
                assert!(
                    !(rgb[0] > 230 && rgb[1] < 30 && rgb[2] < 30),
                    "asomó rojo oculto en página {i}"
                );
                if rgb == [0, 255, 0] {
                    green += 1
                }
                if x >= dx && y >= dy && x < dx + w as u32 && y < dy + h as u32 {
                    if pixel != orig.get_pixel(x - dx, y - dy) {
                        different += 1
                    }
                } else {
                    assert_eq!(rgb, [255; 3], "margen página {i}")
                }
            }
            assert!(green > 100);
            assert!(different < 100, "página {i}: {different} píxeles distintos");
        }
    }

    #[test]
    #[ignore = "requiere el motor PDFium real"]
    fn real_resize_keeps_scan_image_bytes_and_native_text_in_a_mixed_pdf() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("mixto.pdf");
        let dst = dir.path().join("ajustado.pdf");
        let bytes = include_bytes!("../tests/fixtures/ocr-mixto.pdf");
        fs::write(&src, bytes).unwrap();
        let review = inspect(&src).unwrap();
        let request = Request {
            size: Size::from_mm_text("153,5", "205.25").unwrap(),
            orientation: Orientation::Exact,
        };
        crate::save::pdf_copy(std::slice::from_ref(&src), &dst, |stage| {
            resize(&src, stage, &review, request)
        })
        .unwrap();

        let source = Document::load(&src).unwrap();
        let output = Document::load(&dst).unwrap();
        let mut images = 0;
        for (id, obj) in &source.objects {
            if let Ok(stream) = obj.as_stream()
                && stream
                    .dict
                    .get(b"Subtype")
                    .ok()
                    .and_then(|value| value.as_name().ok())
                    == Some(b"Image")
            {
                let saved = output.get_object(*id).unwrap().as_stream().unwrap();
                assert_eq!(saved.content, stream.content);
                images += 1;
            }
        }
        assert!(images > 0);
        let pdfium = crate::engine::pdfium().unwrap();
        let after = pdfium.load_pdf_from_file(&dst, None).unwrap();
        assert_eq!(after.pages().len(), 3);
        let text = |page| after.pages().get(page).unwrap().text().unwrap().all();
        assert!(text(0).contains("TEXTO NATIVO 1936"));
        assert!(text(1).trim().is_empty());
        assert!(text(2).contains("PIE NATIVO 8830"));
        assert_eq!(fs::read(src).unwrap(), bytes);
    }
}
