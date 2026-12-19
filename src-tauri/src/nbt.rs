//! NBT (format binaire de Minecraft), non compressé : juste ce qu'il faut pour lire et écrire servers.dat
//! (liste « Multijoueur » du jeu). Lecture tolérante et bornée : un fichier abîmé ou hostile ne fait jamais planter.
use anyhow::{bail, Result};
use std::path::Path;

/// Un tag NBT. Les compounds gardent l'ordre des clés (le fichier réécrit reste identique au reste près).
#[derive(Clone, Debug, PartialEq)]
pub enum Tag {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<i8>),
    String(String),
    /// (type des éléments, éléments)
    List(u8, Vec<Tag>),
    Compound(Vec<(String, Tag)>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
}

const MAX_DEPTH: usize = 256;

impl Tag {
    pub fn id(&self) -> u8 {
        match self {
            Tag::Byte(_) => 1,
            Tag::Short(_) => 2,
            Tag::Int(_) => 3,
            Tag::Long(_) => 4,
            Tag::Float(_) => 5,
            Tag::Double(_) => 6,
            Tag::ByteArray(_) => 7,
            Tag::String(_) => 8,
            Tag::List(..) => 9,
            Tag::Compound(_) => 10,
            Tag::IntArray(_) => 11,
            Tag::LongArray(_) => 12,
        }
    }

    /// Valeur d'une clé d'un compound
    pub fn get(&self, key: &str) -> Option<&Tag> {
        match self {
            Tag::Compound(v) => v.iter().find(|(k, _)| k == key).map(|(_, t)| t),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Tag::String(s) => Some(s),
            _ => None,
        }
    }
}

struct Reader<'a> {
    b: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if n > self.b.len() - self.pos {
            bail!("NBT tronqué");
        }
        let s = &self.b[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8> { Ok(self.take(1)?[0]) }
    fn i16(&mut self) -> Result<i16> { Ok(i16::from_be_bytes(self.take(2)?.try_into()?)) }
    fn u16(&mut self) -> Result<u16> { Ok(u16::from_be_bytes(self.take(2)?.try_into()?)) }
    fn i32(&mut self) -> Result<i32> { Ok(i32::from_be_bytes(self.take(4)?.try_into()?)) }
    fn i64(&mut self) -> Result<i64> { Ok(i64::from_be_bytes(self.take(8)?.try_into()?)) }
    /// Longueur de tableau / liste : refuse les longueurs négatives ou plus grandes que le fichier
    fn len(&mut self, elem: usize) -> Result<usize> {
        let n = self.i32()?;
        if n < 0 {
            return Ok(0);
        }
        let n = n as usize;
        if n.saturating_mul(elem.max(1)) > self.b.len() - self.pos {
            bail!("NBT : longueur invalide");
        }
        Ok(n)
    }
    fn string(&mut self) -> Result<String> {
        let n = self.u16()? as usize;
        // MUTF-8 de Java : identique à l'UTF-8 pour le texte courant
        Ok(String::from_utf8_lossy(self.take(n)?).into_owned())
    }

    fn payload(&mut self, t: u8, depth: usize) -> Result<Tag> {
        if depth > MAX_DEPTH {
            bail!("NBT trop imbriqué");
        }
        Ok(match t {
            1 => Tag::Byte(self.u8()? as i8),
            2 => Tag::Short(self.i16()?),
            3 => Tag::Int(self.i32()?),
            4 => Tag::Long(self.i64()?),
            5 => Tag::Float(f32::from_bits(self.i32()? as u32)),
            6 => Tag::Double(f64::from_bits(self.i64()? as u64)),
            7 => {
                let n = self.len(1)?;
                Tag::ByteArray(self.take(n)?.iter().map(|&x| x as i8).collect())
            }
            8 => Tag::String(self.string()?),
            9 => {
                let it = self.u8()?;
                let n = self.len(1)?;
                let mut v = Vec::with_capacity(n.min(4096));
                for _ in 0..n {
                    v.push(self.payload(it, depth + 1)?);
                }
                Tag::List(it, v)
            }
            10 => {
                let mut v = Vec::new();
                loop {
                    let tt = self.u8()?;
                    if tt == 0 {
                        break;
                    }
                    let k = self.string()?;
                    v.push((k, self.payload(tt, depth + 1)?));
                }
                Tag::Compound(v)
            }
            11 => {
                let n = self.len(4)?;
                Tag::IntArray((0..n).map(|_| self.i32()).collect::<Result<_>>()?)
            }
            12 => {
                let n = self.len(8)?;
                Tag::LongArray((0..n).map(|_| self.i64()).collect::<Result<_>>()?)
            }
            _ => bail!("NBT : type de tag inconnu ({t})"),
        })
    }
}

/// Lit un fichier NBT non compressé : (nom de la racine, tag racine)
pub fn read(b: &[u8]) -> Result<(String, Tag)> {
    let mut r = Reader { b, pos: 0 };
    let t = r.u8()?;
    if t == 0 {
        bail!("NBT vide");
    }
    let name = r.string()?;
    let root = r.payload(t, 0)?;
    Ok((name, root))
}

fn wstr(out: &mut Vec<u8>, s: &str) {
    let b = s.as_bytes();
    let n = b.len().min(u16::MAX as usize);
    out.extend_from_slice(&(n as u16).to_be_bytes());
    out.extend_from_slice(&b[..n]);
}

fn wpayload(out: &mut Vec<u8>, t: &Tag) {
    match t {
        Tag::Byte(v) => out.push(*v as u8),
        Tag::Short(v) => out.extend_from_slice(&v.to_be_bytes()),
        Tag::Int(v) => out.extend_from_slice(&v.to_be_bytes()),
        Tag::Long(v) => out.extend_from_slice(&v.to_be_bytes()),
        Tag::Float(v) => out.extend_from_slice(&v.to_bits().to_be_bytes()),
        Tag::Double(v) => out.extend_from_slice(&v.to_bits().to_be_bytes()),
        Tag::ByteArray(v) => {
            out.extend_from_slice(&(v.len() as i32).to_be_bytes());
            out.extend(v.iter().map(|&x| x as u8));
        }
        Tag::String(s) => wstr(out, s),
        Tag::List(it, v) => {
            // liste vide : type End (0), comme le jeu
            out.push(if v.is_empty() { 0 } else { *it });
            out.extend_from_slice(&(v.len() as i32).to_be_bytes());
            for x in v {
                wpayload(out, x);
            }
        }
        Tag::Compound(v) => {
            for (k, x) in v {
                out.push(x.id());
                wstr(out, k);
                wpayload(out, x);
            }
            out.push(0);
        }
        Tag::IntArray(v) => {
            out.extend_from_slice(&(v.len() as i32).to_be_bytes());
            for x in v {
                out.extend_from_slice(&x.to_be_bytes());
            }
        }
        Tag::LongArray(v) => {
            out.extend_from_slice(&(v.len() as i32).to_be_bytes());
            for x in v {
                out.extend_from_slice(&x.to_be_bytes());
            }
        }
    }
}

pub fn write(name: &str, root: &Tag) -> Vec<u8> {
    let mut out = vec![root.id()];
    wstr(&mut out, name);
    wpayload(&mut out, root);
    out
}

/// Serveurs (nom, adresse) d'un servers.dat déjà lu
pub fn servers_of(root: &Tag) -> Vec<(String, String)> {
    let Some(Tag::List(_, list)) = root.get("servers") else { return vec![] };
    list.iter()
        .filter_map(|s| {
            let ip = s.get("ip")?.as_str()?.trim();
            if ip.is_empty() {
                return None;
            }
            Some((s.get("name").and_then(Tag::as_str).unwrap_or("").to_owned(), ip.to_owned()))
        })
        .collect()
}

/// [(nom, ip)] d'un servers.dat. Jamais d'erreur : fichier absent ou abîmé = liste vide.
pub fn read_servers(path: &Path) -> Vec<(String, String)> {
    std::fs::read(path).ok().and_then(|b| read(&b).ok()).map(|(_, r)| servers_of(&r)).unwrap_or_default()
}

/// Ajoute un serveur à la liste du jeu (servers.dat) s'il n'y est pas déjà. Les autres entrées (icônes, réglages) sont gardées.
/// Retourne false si l'adresse était déjà présente.
pub fn add_server(path: &Path, name: &str, ip: &str) -> Result<bool> {
    let (root_name, mut root) = match std::fs::read(path) {
        Ok(b) => read(&b)?, // fichier illisible : on refuse plutôt que d'écraser la liste du joueur
        Err(_) => (String::new(), Tag::Compound(vec![])),
    };
    let Tag::Compound(fields) = &mut root else { bail!("servers.dat invalide") };
    if !fields.iter().any(|(k, _)| k == "servers") {
        fields.push(("servers".into(), Tag::List(10, vec![])));
    }
    let Some((_, Tag::List(it, list))) = fields.iter_mut().find(|(k, _)| k == "servers") else { bail!("servers.dat invalide") };
    if list.iter().any(|s| s.get("ip").and_then(Tag::as_str).is_some_and(|x| x.trim().eq_ignore_ascii_case(ip.trim()))) {
        return Ok(false);
    }
    *it = 10;
    list.push(Tag::Compound(vec![
        ("name".into(), Tag::String(name.to_owned())),
        ("ip".into(), Tag::String(ip.trim().to_owned())),
    ]));
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p)?;
    }
    let tmp = path.with_extension("dat.tmp");
    std::fs::write(&tmp, write(&root_name, &root))?;
    std::fs::rename(&tmp, path)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// servers.dat écrit à la main, octet par octet, comme le produit le jeu
    fn sample() -> Vec<u8> {
        let mut b = vec![10, 0, 0]; // compound racine, nom ""
        b.extend([9, 0, 7]); b.extend(b"servers"); b.push(10); b.extend(2i32.to_be_bytes());
        // serveur 1 : name, ip, icon, acceptTextures
        b.push(8); b.extend([0, 4]); b.extend(b"name"); b.extend([0, 5]); b.extend(b"Hello");
        b.push(8); b.extend([0, 2]); b.extend(b"ip"); b.extend([0, 13]); b.extend(b"play.test.net");
        b.push(8); b.extend([0, 4]); b.extend(b"icon"); b.extend([0, 3]); b.extend(b"AAA");
        b.push(1); b.extend([0, 14]); b.extend(b"acceptTextures"); b.push(1);
        b.push(0);
        // serveur 2 : sans ip -> ignoré
        b.push(8); b.extend([0, 4]); b.extend(b"name"); b.extend([0, 3]); b.extend(b"Bad");
        b.push(0);
        b.push(0); // fin de la racine
        b
    }

    #[test]
    fn read_servers_dat() {
        let (name, root) = read(&sample()).unwrap();
        assert_eq!(name, "");
        assert_eq!(servers_of(&root), vec![("Hello".to_string(), "play.test.net".to_string())]);
    }

    #[test]
    fn roundtrip_is_byte_identical() {
        let b = sample();
        let (n, r) = read(&b).unwrap();
        assert_eq!(write(&n, &r), b);
        // tous les types
        let t = Tag::Compound(vec![
            ("b".into(), Tag::Byte(-3)), ("s".into(), Tag::Short(-300)), ("i".into(), Tag::Int(70000)),
            ("l".into(), Tag::Long(-1 << 40)), ("f".into(), Tag::Float(1.5)), ("d".into(), Tag::Double(-2.25)),
            ("ba".into(), Tag::ByteArray(vec![1, -1])), ("st".into(), Tag::String("é§".into())),
            ("li".into(), Tag::List(3, vec![Tag::Int(1), Tag::Int(2)])), ("ia".into(), Tag::IntArray(vec![5, -5])),
            ("la".into(), Tag::LongArray(vec![9])), ("c".into(), Tag::Compound(vec![])),
        ]);
        let w = write("root", &t);
        assert_eq!(read(&w).unwrap(), ("root".to_string(), t));
    }

    #[test]
    fn hostile_input_never_panics() {
        assert!(read(&[]).is_err());
        assert!(read(&[10, 0]).is_err());
        // liste annonçant 2 milliards d'éléments
        let mut b = vec![10, 0, 0, 9, 0, 1, b'x', 10];
        b.extend(i32::MAX.to_be_bytes());
        assert!(read(&b).is_err());
        // chaîne plus longue que le fichier
        assert!(read(&[8, 0, 0, 0xff, 0xff, b'a']).is_err());
        // imbrication extrême
        let mut deep = vec![10, 0, 0];
        for _ in 0..1000 { deep.extend([10, 0, 1, b'a']); }
        assert!(read(&deep).is_err());
        for cut in 0..sample().len() {
            let _ = read(&sample()[..cut]); // aucune panique sur un fichier tronqué
        }
        assert!(read_servers(Path::new("/chemin/qui/n/existe/pas/servers.dat")).is_empty());
    }

    #[test]
    fn add_server_keeps_existing_entries() {
        let dir = std::env::temp_dir().join(format!("solvarix-nbt-{}", uuid::Uuid::new_v4().simple()));
        let p = dir.join("servers.dat");
        // fichier absent : créé
        assert!(add_server(&p, "Local", "127.0.0.1:25566").unwrap());
        assert_eq!(read_servers(&p), vec![("Local".to_string(), "127.0.0.1:25566".to_string())]);
        // fichier du jeu : l'icône et les réglages sont conservés
        std::fs::write(&p, sample()).unwrap();
        assert!(add_server(&p, "Autre", "mc.autre.fr").unwrap());
        assert!(!add_server(&p, "Doublon", "PLAY.test.net").unwrap());
        let (_, root) = read(&std::fs::read(&p).unwrap()).unwrap();
        assert_eq!(servers_of(&root).len(), 2);
        let Some(Tag::List(_, l)) = root.get("servers") else { panic!() };
        assert_eq!(l[0].get("icon").and_then(Tag::as_str), Some("AAA"));
        assert_eq!(l.len(), 3);
        // fichier illisible : refusé, pas écrasé
        std::fs::write(&p, b"\x0a\x00").unwrap();
        assert!(add_server(&p, "X", "x.fr").is_err());
        assert_eq!(std::fs::read(&p).unwrap(), b"\x0a\x00");
        let _ = std::fs::remove_dir_all(dir);
    }
}
