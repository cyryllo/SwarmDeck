//! Gałąź git katalogu - prosto z pliku .git/HEAD (bez uruchamiania gita; wołane co sekundę dla Pulpitu).

use std::path::Path;

pub fn galaz(katalog: &Path) -> Option<String> {
    let mut k = Some(katalog);
    while let Some(d) = k {
        let git = d.join(".git");
        if git.is_dir() {
            return z_head(&std::fs::read_to_string(git.join("HEAD")).ok()?);
        }
        if git.is_file() {
            // worktree / submoduł: w pliku .git jest „gitdir: ścieżka”
            let tresc = std::fs::read_to_string(&git).ok()?;
            let gitdir = tresc.trim().strip_prefix("gitdir:")?.trim();
            let gitdir = if Path::new(gitdir).is_absolute() { Path::new(gitdir).to_path_buf() } else { d.join(gitdir) };
            return z_head(&std::fs::read_to_string(gitdir.join("HEAD")).ok()?);
        }
        k = d.parent();
    }
    None
}

fn z_head(head: &str) -> Option<String> {
    let head = head.trim();
    match head.strip_prefix("ref: refs/heads/") {
        Some(g) => Some(g.to_string()),
        None if head.len() >= 7 => Some(head[..7].to_string()), // odłączony HEAD - skrót commita
        None => None,
    }
}

#[cfg(test)]
mod testy {
    use super::*;

    #[test]
    fn galaz_z_katalogu_i_podkatalogu() {
        let d = std::env::temp_dir().join(format!("swarmdeck-git-{}", std::process::id()));
        std::fs::create_dir_all(d.join(".git")).unwrap();
        std::fs::create_dir_all(d.join("src/glebiej")).unwrap();
        std::fs::write(d.join(".git/HEAD"), "ref: refs/heads/rabaty\n").unwrap();
        assert_eq!(galaz(&d).as_deref(), Some("rabaty"));
        assert_eq!(galaz(&d.join("src/glebiej")).as_deref(), Some("rabaty"));
        std::fs::write(d.join(".git/HEAD"), "0123456789abcdef\n").unwrap();
        assert_eq!(galaz(&d).as_deref(), Some("0123456"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
