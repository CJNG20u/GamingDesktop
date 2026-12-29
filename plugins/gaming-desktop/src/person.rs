//! The person signed in: the account's name and the picture Windows keeps for it. Read on this PC, sent nowhere.
use crate::model::Art;
use windows::{Win32::{Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree}, Security::{Authorization::ConvertSidToStringSidW, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser}, System::Threading::{GetCurrentProcess, OpenProcessToken}}, core::PWSTR};
use winrust_common::reg;

pub fn person() -> (String, Art) {
    let pictures = sid().map(|s| format!(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\AccountPicture\Users\{s}"));
    let file = pictures.and_then(|k| ["Image192", "Image240", "Image96", "Image448"].iter().filter_map(|n| reg::get_text(&k, n)).find(|f| std::path::Path::new(f).is_file()));
    (std::env::var("USERNAME").unwrap_or_default(), Art { files: file.into_iter().map(Into::into).collect(), ..Default::default() })
}

fn sid() -> Option<String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
        let (mut buf, mut n) = ([0u64; 32], 0);
        let read = GetTokenInformation(token, TokenUser, Some(buf.as_mut_ptr().cast()), size_of_val(&buf) as u32, &mut n);
        let _ = CloseHandle(token);
        read.ok()?;
        let mut text = PWSTR::null();
        ConvertSidToStringSidW((*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut text).ok()?;
        let s = text.to_string().ok();
        LocalFree(Some(HLOCAL(text.0.cast())));
        s
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_account_is_known() {
        assert!(super::sid().is_some_and(|s| s.starts_with("S-1-")));
        assert!(!super::person().0.is_empty());
    }
}
