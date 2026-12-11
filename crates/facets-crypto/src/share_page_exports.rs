use std::cell::RefCell;

use zeroize::Zeroizing;

use crate::{FileRevisionRendition, ShareLinkAddress, ShareLinkError, ShareLinkKeys, SharePayload};

const DONE: u32 = 0;
const NOT_STARTED: u32 = 100;

#[derive(Default)]
struct SharePage {
    input: Zeroizing<Vec<u8>>,
    output: Zeroizing<Vec<u8>>,
    keys: Option<ShareLinkKeys>,
    payload: Option<SharePayload>,
}

thread_local! {
    static PAGE: RefCell<SharePage> = RefCell::new(SharePage::default());
}

fn code(error: ShareLinkError) -> u32 {
    match error {
        ShareLinkError::MalformedLink => 1,
        ShareLinkError::PasswordMismatch => 2,
        ShareLinkError::PasswordMemoryUnavailable => 3,
        ShareLinkError::PayloadRefused => 4,
        ShareLinkError::PayloadMalformed => 5,
        ShareLinkError::PayloadTooLarge => 6,
        ShareLinkError::EntropyUnavailable => 7,
    }
}

fn answer(page: &mut SharePage, result: Result<Vec<u8>, ShareLinkError>) -> u32 {
    page.input = Zeroizing::default();
    match result {
        Ok(output) => {
            page.output = Zeroizing::new(output);
            DONE
        }
        Err(error) => code(error),
    }
}

#[no_mangle]
extern "C" fn share_input(len: u32) -> *mut u8 {
    PAGE.with_borrow_mut(|page| {
        page.input = Zeroizing::new(vec![0; len as usize]);
        page.input.as_mut_ptr()
    })
}

#[no_mangle]
extern "C" fn share_output() -> *const u8 {
    PAGE.with_borrow(|page| page.output.as_ptr())
}

#[no_mangle]
extern "C" fn share_output_len() -> u32 {
    PAGE.with_borrow(|page| page.output.len() as u32)
}

#[no_mangle]
extern "C" fn share_begin(share_id_len: u32, fragment_len: u32) -> u32 {
    PAGE.with_borrow_mut(|page| {
        let begun = (|| {
            let (share_id, rest) = page
                .input
                .split_at_checked(share_id_len as usize)
                .ok_or(ShareLinkError::MalformedLink)?;
            let (fragment, password) = rest
                .split_at_checked(fragment_len as usize)
                .ok_or(ShareLinkError::MalformedLink)?;
            let text = |bytes| {
                std::str::from_utf8(bytes)
                    .map_err(|std::str::Utf8Error { .. }| ShareLinkError::MalformedLink)
            };
            let link = ShareLinkAddress::from_parts(text(share_id)?, text(fragment)?)?;
            let password = if link.has_password() {
                Some(text(password)?)
            } else {
                None
            };
            link.keys(password)
        })();
        match begun {
            Ok(keys) => {
                let auth = keys.auth().to_text().as_bytes().to_vec();
                page.keys = Some(keys);
                answer(page, Ok(auth))
            }
            Err(error) => answer(page, Err(error)),
        }
    })
}

#[no_mangle]
extern "C" fn share_open() -> u32 {
    PAGE.with_borrow_mut(|page| {
        let Some(keys) = page.keys.as_ref() else {
            return NOT_STARTED;
        };
        match keys.open(&page.input) {
            Ok(payload) => {
                let description = payload.describe();
                page.payload = Some(payload);
                answer(page, Ok(description))
            }
            Err(error) => answer(page, Err(error)),
        }
    })
}

#[no_mangle]
extern "C" fn share_decrypt(preview: u32, frame_index: u32) -> u32 {
    PAGE.with_borrow_mut(|page| {
        let Some(payload) = page.payload.as_ref() else {
            return NOT_STARTED;
        };
        let rendition = if preview == 0 {
            FileRevisionRendition::Original
        } else {
            FileRevisionRendition::Preview
        };
        let frame = payload
            .decrypt_frame(rendition, u64::from(frame_index), &page.input)
            .map(|plaintext| plaintext.to_vec());
        answer(page, frame)
    })
}
