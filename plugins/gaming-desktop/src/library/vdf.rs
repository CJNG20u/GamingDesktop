//! Valve's formats: the text KeyValues of manifests and settings, and the binary `appinfo.vdf` with names and types.
use std::collections::{HashMap, HashSet};

#[derive(Debug, PartialEq)]
pub enum Node { Text(String), Map(Vec<(String, Node)>) }

impl Node {
    pub fn get(&self, key: &str) -> Option<&Node> {
        let Node::Map(m) = self else { return None };
        m.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v)
    }
    pub fn at(&self, path: &[&str]) -> Option<&Node> { path.iter().try_fold(self, |n, k| n.get(k)) }
    pub fn text(&self, key: &str) -> Option<&str> { match self.get(key)? { Node::Text(t) => Some(t), Node::Map(_) => None } }
    pub fn number(&self, key: &str) -> u64 { self.text(key).and_then(|t| t.parse().ok()).unwrap_or(0) }
    pub fn entries(&self) -> &[(String, Node)] { match self { Node::Map(m) => m, Node::Text(_) => &[] } }
}

/// Never fails: a file cut short (Steam writes them while it runs) gives what was read so far.
pub fn parse(src: &str) -> Node {
    let mut chars = src.chars().peekable();
    Node::Map(map(&mut chars, 0))
}

enum Tok { Text(String), Open, Close }

fn token(c: &mut std::iter::Peekable<std::str::Chars>) -> Option<Tok> {
    loop {
        match c.next()? {
            '{' => return Some(Tok::Open),
            '}' => return Some(Tok::Close),
            '/' if c.peek() == Some(&'/') => { while c.next_if(|&x| x != '\n').is_some() {} }
            '"' => {
                let mut s = String::new();
                while let Some(x) = c.next() {
                    match x {
                        '"' => break,
                        '\\' => match c.next() { Some('n') => s.push('\n'), Some('t') => s.push('\t'), Some(o) => s.push(o), None => break },
                        x => s.push(x),
                    }
                }
                return Some(Tok::Text(s));
            }
            _ => {}
        }
    }
}

fn map(c: &mut std::iter::Peekable<std::str::Chars>, depth: usize) -> Vec<(String, Node)> {
    let mut out = vec![];
    while let Some(Tok::Text(key)) = token(c) {
        match token(c) {
            Some(Tok::Text(v)) => out.push((key, Node::Text(v))),
            Some(Tok::Open) if depth < 64 => out.push((key, Node::Map(map(c, depth + 1)))),
            _ => break,
        }
    }
    out
}

/// Name and type ("game", "tool", "dlc"...) of the `wanted` apps from `appcache\appinfo.vdf` (formats 27, 28 and 29).
pub fn app_names(b: &[u8], wanted: &HashSet<u32>) -> HashMap<u32, (String, String)> {
    let mut out = HashMap::new();
    let Some(magic) = u32_at(b, 0) else { return out };
    let version = magic & 0xff;
    if magic >> 8 != 0x07_5644 || !(0x27..=0x29).contains(&version) { return out }
    let strings: Vec<&[u8]> = if version == 0x29 {
        let Some(at) = b.get(8..16).map(|x| u64::from_le_bytes(x.try_into().unwrap()) as usize) else { return out };
        let n = u32_at(b, at).unwrap_or(0) as usize;
        b.get(at.saturating_add(4)..).unwrap_or(&[]).split(|&x| x == 0).take(n).collect()
    } else { vec![] };
    let mut at = if version == 0x29 { 16 } else { 8 };
    let head = if version == 0x27 { 40 } else { 60 }; // after id and size: state, time, token, hash, change (and the second hash)
    while let (Some(id), Some(size)) = (u32_at(b, at), u32_at(b, at + 4)) {
        if id == 0 { break }
        let (body, end) = (at + 8, (at + 8).saturating_add(size as usize));
        if wanted.contains(&id) && let Some(data) = b.get(body + head..end.min(b.len())) {
            let mut r = Reader { b: data, at: 0, strings: &strings, table: version == 0x29, found: (None, None) };
            let _ = r.map(0, "");
            if let (Some(name), kind) = r.found { out.insert(id, (name, kind.unwrap_or_default().to_lowercase())); }
        }
        at = end;
    }
    out
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> { Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?)) }

struct Reader<'a> { b: &'a [u8], at: usize, strings: &'a [&'a [u8]], table: bool, found: (Option<String>, Option<String>) }

impl<'a> Reader<'a> {
    fn cstr(&mut self) -> Option<&'a [u8]> {
        let rest = self.b.get(self.at..)?;
        let n = rest.iter().position(|&x| x == 0)?;
        self.at += n + 1;
        Some(&rest[..n])
    }
    fn map(&mut self, depth: usize, parent: &str) -> Option<()> {
        loop {
            let kind = *self.b.get(self.at)?;
            self.at += 1;
            if kind == 8 { return Some(()) }
            let key = if self.table { let i = u32_at(self.b, self.at)?; self.at += 4; *self.strings.get(i as usize)? } else { self.cstr()? };
            match kind {
                0 if depth < 32 => {
                    let name = String::from_utf8_lossy(key).to_lowercase();
                    self.map(depth + 1, if depth <= 1 { &name } else { "" })?;
                }
                1 => {
                    let v = self.cstr()?;
                    if depth == 2 && parent == "common" {
                        let v = || Some(String::from_utf8_lossy(v).into_owned());
                        if key.eq_ignore_ascii_case(b"name") { self.found.0 = v() } else if key.eq_ignore_ascii_case(b"type") { self.found.1 = v() }
                    }
                }
                2 | 3 | 4 | 6 => self.at += 4,
                7 | 10 => self.at += 8,
                _ => return None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_manifest_and_survives_a_cut_one() {
        let t = "\"AppState\"\n{\n\t\"appid\"\t\t\"730\"\n\t// note\n\t\"name\"\t\"Say \\\"hi\\\"\"\n\t\"path\" \"C:\\\\Games\"\n\t\"InstalledDepots\" { \"1\" { \"size\" \"5\" } }\n}\n";
        let v = parse(t);
        let app = v.get("appstate").unwrap();
        assert_eq!((app.number("appid"), app.text("name"), app.text("path")), (730, Some("Say \"hi\""), Some(r"C:\Games")));
        assert_eq!(v.at(&["AppState", "InstalledDepots", "1"]).unwrap().number("size"), 5);
        assert_eq!(parse(&t[..60]).get("AppState").unwrap().number("appid"), 730);
        assert_eq!(parse("").entries().len(), 0);
    }

    fn appinfo(version: u8, table: bool) -> Vec<u8> {
        let names = ["appinfo", "common", "name", "type", "extended", "gameid"];
        let key = |out: &mut Vec<u8>, k: &str| if table { out.extend((names.iter().position(|n| *n == k).unwrap() as u32).to_le_bytes()) } else { out.extend(k.as_bytes()); out.push(0) };
        let mut kv = vec![0u8]; key(&mut kv, "appinfo");
        kv.push(0); key(&mut kv, "common");
        kv.push(1); key(&mut kv, "name"); kv.extend(b"Half-Life\0");
        kv.push(2); key(&mut kv, "gameid"); kv.extend(70u32.to_le_bytes());
        kv.push(1); key(&mut kv, "type"); kv.extend(b"Game\0"); kv.push(8);
        kv.push(0); key(&mut kv, "extended"); kv.push(1); key(&mut kv, "name"); kv.extend(b"wrong\0"); kv.push(8);
        kv.extend([8, 8]);
        let mut out = vec![version, 0x44, 0x56, 0x07, 1, 0, 0, 0];
        if table { out.extend(0u64.to_le_bytes()) }
        let head = if version == 0x27 { 40 } else { 60 };
        for id in [10u32, 70] { out.extend(id.to_le_bytes()); out.extend(((head + kv.len()) as u32).to_le_bytes()); out.extend(vec![0; head]); out.extend(&kv) }
        out.extend(0u32.to_le_bytes());
        if table {
            let at = out.len() as u64;
            out[8..16].copy_from_slice(&at.to_le_bytes());
            out.extend((names.len() as u32).to_le_bytes());
            for n in names { out.extend(n.as_bytes()); out.push(0) }
        }
        out
    }

    #[test]
    fn reads_names_from_every_appinfo_format() {
        let want = HashSet::from([70]);
        for (v, table) in [(0x27, false), (0x28, false), (0x29, true)] {
            let file = appinfo(v, table);
            assert_eq!(app_names(&file, &want), HashMap::from([(70, ("Half-Life".into(), "game".into()))]), "format {v:x}");
            for cut in 0..file.len() { let _ = app_names(&file[..cut], &want); } // never panics on a file being written
        }
        assert!(app_names(b"garbage!", &want).is_empty());
    }
}
