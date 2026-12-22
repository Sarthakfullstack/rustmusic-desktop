use crate::app::music_app::MusicApp;

/// D'où vient le texte affiché.
#[derive(Debug, PartialEq, Eq)]
pub enum LyricsOrigin {
    /// Un fichier posé à côté du morceau, par son extension.
    File(&'static str),
    /// Une autre source, par la clé de son libellé.
    Source(&'static str),
}

/// `from_words_file` : le texte affiché sort du fichier mot à mot posé à côté.
pub fn lyrics_origin_of(source: &str, from_words_file: bool) -> Option<LyricsOrigin> {
    use crate::core::audio_lyrics::sidecar::{LRC_EXT, LYRICSFILE_EXT};
    if from_words_file {
        return Some(LyricsOrigin::File(LYRICSFILE_EXT));
    }
    match source {
        "sidecar" => Some(LyricsOrigin::File(LRC_EXT)),
        "embedded" => Some(LyricsOrigin::Source("mini.src_embedded")),
        "lrclib" => Some(LyricsOrigin::Source("mini.src_lrclib")),
        "manual" => Some(LyricsOrigin::Source("mini.src_manual")),
        "server" => Some(LyricsOrigin::Source("mini.src_server")),
        _ => None,
    }
}

/// Source à nommer : LRCLIB pour ses mots posés sur les lignes du fichier, quand ils s'affichent.
pub fn lyrics_source_shown(source: &str, words_online: bool, words: bool) -> &str {
    if words_online && words { "lrclib" } else { source }
}

/// Sans pochette, fond graphite calme et sobre (pas de dégradé arc-en-ciel).
pub fn lyrics_fallback(_path: Option<&str>) -> Vec<karbon_ui::ui::prelude::Background> {
    use karbon_ui::ui::prelude::{Color, GradientStop, LinearGradient};
    vec![LinearGradient::new(
        135.,
        [
            GradientStop { position: 0., color: Color::rgba(22, 26, 24, 255) },
            GradientStop { position: 0.55, color: Color::rgba(14, 17, 16, 255) },
            GradientStop { position: 1., color: Color::rgba(10, 12, 11, 255) },
        ],
    )
    .into()]
}

impl crate::models::player::LyricsState {
    /// Le message d'erreur du chargement, vide sans erreur.
    pub fn error_text(&self) -> &str {
        self.error.as_deref().unwrap_or_default()
    }

    /// Les paroles non synchronisées, quand il y en a.
    pub fn plain_text(&self) -> Option<&str> {
        self.plain.as_deref().filter(|p| !p.is_empty())
    }
}

impl MusicApp {
    /// Les mots sont suivis : il y en a, et le réglage le veut.
    pub fn lyrics_words(&self) -> bool {
        !self.views.lyrics.words.is_empty() && self.setting_or_default("lyrics_word_sync") == "true"
    }

    /// D'où viennent les paroles affichées : le fichier réellement lu, par son extension, sinon
    /// la source (tags, LRCLIB…).
    pub fn lyrics_origin(&self) -> Option<String> {
        let ly = &self.views.lyrics;
        let words = self.lyrics_words();
        let online = ly.words_online && words;
        let source = lyrics_source_shown(&ly.source, ly.words_online, words);
        Some(match lyrics_origin_of(source, !online && ly.words_file && (words || ly.lines_from_words))? {
            LyricsOrigin::File(ext) => karbon_ui::intl::t("mini.src_file").replace("{ext}", &format!(".{ext}")),
            LyricsOrigin::Source(key) => karbon_ui::intl::t(key),
        })
    }

    /// Sous « Pas de paroles » : rien de trouvé, ou du texte brut masqué par les réglages.
    pub fn lyrics_empty_desc(&self) -> String {
        karbon_ui::intl::t(if self.views.lyrics.plain_hidden { "lyrics.plain_hidden_desc" } else { "lyrics.empty_desc" })
    }

    /// Les lignes affichées : mot à mot, sinon ligne à ligne.
    pub fn lyrics_lines(&self) -> &[crate::models::player::LyricLine] {
        if self.lyrics_words() { &self.views.lyrics.words } else { &self.views.lyrics.lines }
    }

    /// Décalage de synchronisation des paroles en ms (positif = retarde les paroles, utile en Bluetooth).
    pub fn lyrics_offset_ms(&self) -> i64 {
        self.setting_or_default("lyrics_offset_ms")
            .parse::<i64>()
            .unwrap_or(0)
            .clamp(-2000, 2000)
    }

    pub fn lyrics_offset_label(&self) -> String {
        let ms = self.lyrics_offset_ms();
        if ms > 0 { format!("+{ms} ms") } else { format!("{ms} ms") }
    }

    /// Position de lecture (ms), corrigée par le décalage utilisateur.
    pub fn lyrics_ms(&self) -> f64 {
        (self.data.player.position * 1000. - self.lyrics_offset_ms() as f64).max(0.)
    }

    /// La dernière ligne commencée (recherche binaire robuste).
    pub fn lyrics_active(&self) -> Option<usize> {
        let ms = self.lyrics_ms();
        self.lyrics_lines().partition_point(|l| l.at <= ms).checked_sub(1)
    }

    /// Des paroles mot à mot sont à l'écran : l'horloge doit battre vite.
    pub fn lyrics_fast(&self) -> bool {
        (self.menu == Some(crate::models::app::Menu::Lyrics) || self.views.mini.lyrics_open()) && self.lyrics_words()
    }
}

#[cfg(test)]
mod tests;
