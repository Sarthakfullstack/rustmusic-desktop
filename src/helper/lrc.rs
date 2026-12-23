//! Paroles synchronisées au format LRC (`[mm:ss.xx] texte`) et LRC enrichi mot à mot
//! (`[mm:ss.xx]v1:<mm:ss.xxx>Mot <mm:ss.xxx>mot<mm:ss.xxx>`).

use crate::models::player::{LyricLine, LyricWord};

/// Durée prêtée au dernier mot quand aucun horodatage de fin ne le suit.
const LAST_WORD_MS: f64 = 1000.;

/// Parse `mm:ss[.frac]`, `mm:ss:frac`, or `hh:mm:ss[.frac]` into milliseconds.
fn parse_timestamp_ms(mark: &str) -> Option<f64> {
    let mark = mark.trim();
    let (m, s) = mark.split_once(':')?;
    let (hours, minutes, sec_part) = if let Some((m2, s2)) = s.split_once(':') {
        // hh:mm:ss.frac vs legacy LRC mm:ss:centiseconds
        if s2.contains('.') {
            (m.parse::<f64>().ok()?, m2.parse::<f64>().ok()?, s2)
        } else {
            (0., m.parse::<f64>().ok()?, s)
        }
    } else {
        (0., m.parse::<f64>().ok()?, s)
    };
    let (sec, frac) = sec_part.split_once(['.', ':']).unwrap_or((sec_part, "0"));
    let sec = sec.parse::<f64>().ok()?;
    let frac_ms = if frac.is_empty() || !frac.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    } else if frac.len() >= 3 {
        frac[..3].parse::<f64>().ok()?
    } else {
        let mut val = frac.parse::<f64>().ok()?;
        for _ in frac.len()..3 {
            val *= 10.;
        }
        val
    };
    Some(hours * 3_600_000. + minutes * 60_000. + sec * 1000. + frac_ms)
}

/// Strip leading ELRC / Apple Music voice prefixes such as `v1:`, `v2:`, or `bg:`.
fn strip_voice_prefix(text: &str) -> &str {
    let trimmed = text.trim_start();
    if let Some(rest) = trimmed.strip_prefix("bg:").or_else(|| trimmed.strip_prefix("BG:")) {
        return rest.trim_start();
    }
    if let Some(rest) = trimmed.strip_prefix('v').or_else(|| trimmed.strip_prefix('V')) {
        if let Some((digits, after)) = rest.split_once(':') {
            if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                return after.trim_start();
            }
        }
    }
    trimmed
}

/// Parse inline Enhanced LRC `<mm:ss.xxx>` word/syllable timestamps.
/// Returns `(clean_text, words)` if at least one valid inline timestamp tag is found.
fn parse_enhanced_words(raw: &str, line_at: f64, offset: f64) -> Option<(String, Vec<LyricWord>)> {
    let mut words: Vec<LyricWord> = Vec::new();
    let mut found_tag = false;
    let mut cur_at: Option<f64> = None;
    let mut cur_text = String::new();
    let mut rest = raw;

    while let Some(lt) = rest.find('<') {
        let before = &rest[..lt];
        let after_lt = &rest[lt + 1..];
        let Some(gt) = after_lt.find('>') else {
            cur_text.push_str(rest);
            rest = "";
            break;
        };
        let inside = &after_lt[..gt];
        if let Some(ts) = parse_timestamp_ms(inside) {
            found_tag = true;
            let ts = (ts + offset).max(0.);
            cur_text.push_str(before);
            if !cur_text.is_empty() {
                let start = cur_at.unwrap_or((line_at + offset).max(0.));
                words.push(LyricWord {
                    at: start,
                    end: ts.max(start),
                    text: std::mem::take(&mut cur_text),
                });
            }
            cur_at = Some(ts);
        } else {
            cur_text.push_str(&rest[..lt + 1 + gt + 1]);
        }
        rest = &after_lt[gt + 1..];
    }

    if !found_tag {
        return None;
    }

    cur_text.push_str(rest);
    if !cur_text.is_empty() {
        let start = cur_at.unwrap_or((line_at + offset).max(0.));
        words.push(LyricWord {
            at: start,
            end: start, // filled below from next line or LAST_WORD_MS
            text: cur_text,
        });
    }

    if words.is_empty() {
        return Some((String::new(), words));
    }

    // Normalize word ordering/overlaps cleanly.
    for i in 0..words.len() {
        if i + 1 < words.len() {
            let next_at = words[i + 1].at;
            if words[i].end <= words[i].at && next_at > words[i].at {
                words[i].end = next_at;
            } else if next_at > words[i].at && words[i].end > next_at {
                words[i].end = next_at;
            }
        }
        if words[i].end <= words[i].at {
            words[i].end = words[i].at + LAST_WORD_MS;
        }
    }

    // Trim leading whitespace on first word and trailing whitespace on last word.
    if let Some(first) = words.first_mut() {
        let trimmed = first.text.trim_start().to_string();
        first.text = trimmed;
    }
    if let Some(last) = words.last_mut() {
        let trimmed = last.text.trim_end().to_string();
        last.text = trimmed;
    }
    words.retain(|w| !w.text.is_empty());

    let clean_text = words.iter().map(|w| w.text.as_str()).collect::<String>().trim().to_string();
    Some((clean_text, words))
}

/// Returns `true` if `content` contains Enhanced LRC word-by-word timestamps.
pub fn has_elrc_words(content: &str) -> bool {
    content.contains('<') && parse_lrc(content).iter().any(|l| !l.words.is_empty())
}

/// Lignes triées par instant, décalage `[offset:]` appliqué. Une ligne sans horodatage
/// est rattachée à la ligne horodatée qui la précède, comme traduction.
pub fn parse_lrc(content: &str) -> Vec<LyricLine> {
    let mut offset = 0f64;
    let mut lines: Vec<LyricLine> = Vec::new();
    // Lignes créées par le dernier horodatage lu, qui reçoivent la traduction.
    let mut last = 0..0;
    for raw_value in content.lines() {
        let line = raw_value.trim();
        if line.is_empty() {
            last = 0..0;
            continue;
        }
        let low = line.to_lowercase();
        if let Some(v) = low.strip_prefix("[offset:").and_then(|r| r.strip_suffix(']')) {
            offset = v.trim().parse().unwrap_or(0.);
            continue;
        }
        if ["[ti:", "[ar:", "[al:", "[au:", "[length:", "[by:", "[re:", "[ve:"].iter().any(|m| low.starts_with(m)) {
            continue;
        }
        // Tous les horodatages en tête, puis le texte.
        let mut rest = line;
        let mut instants = Vec::new();
        while let Some(r) = rest.strip_prefix('[') {
            let Some(end) = r.find(']') else { break };
            let mark = &r[..end];
            let Some(ms) = parse_timestamp_ms(mark) else { break };
            instants.push(ms);
            rest = &r[end + 1..];
        }
        if instants.is_empty() {
            // Balise inconnue (`[id:…]`) : ignorée ; texte brut : traduction de la ligne d'avant.
            if !line.starts_with('[') {
                for l in &mut lines[last.clone()] {
                    l.translation.push(line.to_string());
                }
            }
            continue;
        }
        let cleaned_rest = strip_voice_prefix(rest);
        let start = lines.len();
        for t in instants {
            let base_at = (t + offset).max(0.);
            if let Some((clean_text, words)) = parse_enhanced_words(cleaned_rest, t, offset) {
                let at = words.first().map_or(base_at, |w| base_at.min(w.at));
                lines.push(LyricLine { at, text: clean_text, words, ..Default::default() });
            } else {
                lines.push(LyricLine { at: base_at, text: cleaned_rest.trim().to_string(), ..Default::default() });
            }
        }
        last = start..lines.len();
    }
    lines.sort_by(|a, b| a.at.total_cmp(&b.at));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(lines: &[LyricLine]) -> Vec<(f64, &str, Vec<&str>)> {
        lines.iter().map(|l| (l.at, l.text.as_str(), l.translation.iter().map(String::as_str).collect())).collect()
    }

    #[test]
    fn an_untimed_line_is_the_translation_of_the_line_before() {
        let lrc = "[ti:Titre]\n[00:12.34] Original lyric line\nLigne traduite sans horodatage\n[00:16.80] Next original lyric line\nLigne traduite suivante\n";
        assert_eq!(texts(&parse_lrc(lrc)), vec![
            (12_340., "Original lyric line", vec!["Ligne traduite sans horodatage"]),
            (16_800., "Next original lyric line", vec!["Ligne traduite suivante"]),
        ]);
    }

    #[test]
    fn several_untimed_lines_and_repeated_timestamps_share_the_translation() {
        let lrc = "[00:01.00][00:30.00] Refrain\nChorus\nCoro\n[00:10.00] Couplet\n";
        assert_eq!(texts(&parse_lrc(lrc)), vec![
            (1_000., "Refrain", vec!["Chorus", "Coro"]),
            (10_000., "Couplet", vec![]),
            (30_000., "Refrain", vec!["Chorus", "Coro"]),
        ]);
    }

    #[test]
    fn text_before_any_timestamp_after_a_blank_line_or_in_unknown_tags_is_ignored() {
        let lrc = "Texte d'en-tête\n[id:abc]\n[00:05.00] Un\n\nTexte isolé\n[00:06.00] Deux\n[#commentaire]\n";
        assert_eq!(texts(&parse_lrc(lrc)), vec![(5_000., "Un", vec![]), (6_000., "Deux", vec![])]);
    }

    #[test]
    fn the_offset_shifts_every_line() {
        let lrc = "[offset:500]\n[00:01.00] Un\nOne\n";
        assert_eq!(texts(&parse_lrc(lrc)), vec![(1_500., "Un", vec!["One"])]);
    }

    #[test]
    fn enhanced_lrc_with_voice_prefix_duplicate_tags_and_trailing_end_is_parsed() {
        let elrc = "[ti:Back In Black]\n\
[00:26.74]v1:<00:26.74>Back <00:26.995><00:26.995>in <00:27.328><00:27.328>black, <00:28.256><00:28.256>I <00:28.416><00:28.416>hit <00:28.573><00:28.573>the <00:28.735><00:28.735>sack<00:29.425>\n\
[00:35.035]v1:<00:35.035>han<00:35.075><00:35.075>gin' <00:35.394><00:35.394>a<00:35.574><00:35.574>bout<00:35.596>\n";
        assert!(has_elrc_words(elrc));
        let lines = parse_lrc(elrc);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "Back in black, I hit the sack");
        assert!(!lines[0].text.contains('<') && !lines[0].text.contains("v1:"));
        let words: Vec<_> = lines[0].words.iter().map(|w| (w.text.as_str(), w.at, w.end)).collect();
        assert_eq!(words, vec![
            ("Back ", 26_740., 26_995.),
            ("in ", 26_995., 27_328.),
            ("black, ", 27_328., 28_256.),
            ("I ", 28_256., 28_416.),
            ("hit ", 28_416., 28_573.),
            ("the ", 28_573., 28_735.),
            ("sack", 28_735., 29_425.),
        ]);
        // Syllables join without inventing spaces.
        assert_eq!(lines[1].text, "hangin' about");
        assert_eq!(lines[1].words.len(), 4);
    }

    #[test]
    fn enhanced_lrc_applies_offset_and_keeps_plain_angle_brackets() {
        let elrc = "[offset:200]\n[00:01.00]v2:<00:01.00>Hello <00:01.50>world\n[00:03.00]I <3 music\n";
        let lines = parse_lrc(elrc);
        assert_eq!(lines[0].at, 1_200.);
        assert_eq!(lines[0].words[0].at, 1_200.);
        assert_eq!(lines[0].words[0].end, 1_700.);
        assert_eq!(lines[0].words[1].at, 1_700.);
        assert_eq!(lines[1].text, "I <3 music");
        assert!(lines[1].words.is_empty());
    }
}
