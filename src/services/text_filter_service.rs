use crate::config::Config;

pub struct TextFilterService {
    bad_words: &'static [&'static str],
    greetings: &'static [&'static str],
    farewells: &'static [&'static str],
}

impl TextFilterService {
    pub fn new(config: &Config) -> Self {
        Self {
            bad_words: config.kata_buruk,
            greetings: config.kata_sapaan,
            farewells: config.kata_pamit,
        }
    }

    pub fn normalize(text: &str) -> String {
        let mut normalized = String::with_capacity(text.len());

        for character in text.chars() {
            let mapped = match character.to_ascii_lowercase() {
                '0' => 'o',
                '1' => 'i',
                '3' => 'e',
                '4' => 'a',
                '5' => 's',
                '7' => 't',
                value => value,
            };

            if mapped.is_alphanumeric() {
                normalized.push(mapped);
            } else {
                normalized.push(' ');
            }
        }

        normalized.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    pub fn contains_bad_word(&self, text: &str) -> bool {
        self.contains_word(text, self.bad_words)
    }

    pub fn contains_greeting(&self, text: &str) -> bool {
        self.contains_word(text, self.greetings)
    }

    pub fn contains_farewell(&self, text: &str) -> bool {
        self.contains_word(text, self.farewells)
    }

    fn contains_word(&self, text: &str, words: &[&str]) -> bool {
        let normalized = Self::normalize(text);
        let padded = format!(" {normalized} ");

        words.iter().any(|word| {
            let normalized_word = Self::normalize(word);
            padded.contains(&format!(" {normalized_word} "))
        })
    }
}
