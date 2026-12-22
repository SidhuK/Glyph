use std::{ops::Range, rc::Rc};

pub trait SpellChecker {
    fn misspelled(&self, text: &str) -> Vec<Range<usize>>;
    fn guesses(&self, text: &str, word: Range<usize>) -> Vec<String>;
    fn ignore(&self, word: &str);
    fn learn(&self, word: &str);
}

#[cfg(target_os = "macos")]
pub fn spell_checker() -> Option<Rc<dyn SpellChecker>> {
    let checker = appkit::AppKitChecker::new()?;
    Some(Rc::new(checker))
}

#[cfg(not(target_os = "macos"))]
pub fn spell_checker() -> Option<Rc<dyn SpellChecker>> {
    None
}

#[cfg(any(test, target_os = "macos"))]
fn chars_of(text: &str, units: Range<usize>) -> Option<Range<usize>> {
    let place = |unit: usize| {
        let mut seen = 0;
        for (index, character) in text.chars().enumerate() {
            if seen == unit {
                return Some(index);
            }
            seen += character.len_utf16();
        }
        (seen == unit).then(|| text.chars().count())
    };
    Some(place(units.start)?..place(units.end)?)
}

#[cfg(any(test, target_os = "macos"))]
fn units_of(text: &str, chars: Range<usize>) -> Range<usize> {
    let place = |count| text.chars().take(count).map(char::len_utf16).sum::<usize>();
    place(chars.start)..place(chars.end)
}

#[cfg(target_os = "macos")]
mod appkit {
    use std::{ops::Range, ptr};

    use objc2::{MainThreadMarker, class, msg_send, rc::Retained, runtime::AnyObject};
    use objc2_foundation::{NSArray, NSRange, NSString, NSTextCheckingResult, NSTextCheckingType};

    use super::{SpellChecker, chars_of, units_of};

    pub struct AppKitChecker {
        checker: Retained<AnyObject>,
        document: isize,
    }

    impl AppKitChecker {
        pub fn new() -> Option<Self> {
            MainThreadMarker::new()?;
            let checker: Option<Retained<AnyObject>> =
                unsafe { msg_send![class!(NSSpellChecker), sharedSpellChecker] };
            let document = unsafe { msg_send![class!(NSSpellChecker), uniqueSpellDocumentTag] };
            Some(Self {
                checker: checker?,
                document,
            })
        }
    }

    impl SpellChecker for AppKitChecker {
        fn misspelled(&self, text: &str) -> Vec<Range<usize>> {
            let string = NSString::from_str(text);
            let whole = NSRange::new(0, text.encode_utf16().count());
            let found: Retained<NSArray<NSTextCheckingResult>> = unsafe {
                msg_send![&*self.checker,
                    checkString: &*string,
                    range: whole,
                    types: NSTextCheckingType::Spelling.0,
                    options: ptr::null::<AnyObject>(),
                    inSpellDocumentWithTag: self.document,
                    orthography: ptr::null_mut::<*mut AnyObject>(),
                    wordCount: ptr::null_mut::<isize>()]
            };
            found
                .iter()
                .filter_map(|result| {
                    let range = result.range();
                    chars_of(text, range.location..range.location + range.length)
                })
                .collect()
        }

        fn guesses(&self, text: &str, word: Range<usize>) -> Vec<String> {
            let units = units_of(text, word);
            let range = NSRange::new(units.start, units.len());
            let text = NSString::from_str(text);
            let guesses: Option<Retained<NSArray<NSString>>> = unsafe {
                msg_send![&*self.checker,
                    guessesForWordRange: range,
                    inString: &*text,
                    language: ptr::null::<NSString>(),
                    inSpellDocumentWithTag: self.document]
            };
            let guesses = guesses.iter().flat_map(|guesses| guesses.iter());
            guesses.map(|guess| guess.to_string()).collect()
        }

        fn ignore(&self, word: &str) {
            let word = NSString::from_str(word);
            unsafe {
                let _: () = msg_send![&*self.checker,
                    ignoreWord: &*word,
                    inSpellDocumentWithTag: self.document];
            }
        }

        fn learn(&self, word: &str) {
            let word = NSString::from_str(word);
            unsafe {
                let _: () = msg_send![&*self.checker, learnWord: &*word];
            }
        }
    }

    impl Drop for AppKitChecker {
        fn drop(&mut self) {
            unsafe {
                let _: () = msg_send![&*self.checker, closeSpellDocumentWithTag: self.document];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{chars_of, units_of};

    #[test]
    fn words_are_found_after_characters_outside_the_basic_plane() {
        let text = "🙂 teh word";
        assert_eq!(units_of(text, 2..5), 3..6);
        assert_eq!(chars_of(text, 3..6), Some(2..5));
        assert_eq!(chars_of(text, 1..3), None);
        assert_eq!(chars_of(text, 7..11), Some(6..10));
        assert_eq!(chars_of(text, 7..12), None);
    }
}
