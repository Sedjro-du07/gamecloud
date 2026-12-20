//! Internal game jams: the phases and how winners are decided.
//!
//! A jam runs in four phases set by three dates the Bureau chooses:
//! registration until it starts (the theme stays hidden), the jam itself
//! until submissions close, the vote until voting closes, then results
//! once the Bureau publishes them.
//!
//! Each category has two results: the special jury's (people the Bureau
//! invites, with or without an account) and the votes' (the members). The
//! average of each group, out of 5, then the mean of the two. A group that
//! cast no vote for a game is left out rather than counted as zero. Ties go
//! to the game with more votes, then to the one handed in first.
//!
//! The best game is not voted for: it is worked out from the other
//! categories, by weight. The public's favourite is the votes' alone.

/// Where a jam stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Phase {
    /// Teams form; the theme is not revealed yet.
    Registration,
    /// The theme is out; teams make and hand in their game.
    Running,
    /// Submissions are closed; everybody votes.
    Voting,
    /// Voting is closed; the Bureau has not published the results yet.
    Deliberation,
    /// Results are out.
    Results,
}

impl Phase {
    /// The phase at `now`, from the jam's dates (as seconds) and whether
    /// its results are published.
    #[must_use]
    pub const fn at(now: i64, starts: i64, ends: i64, voting_ends: i64, published: bool) -> Self {
        if published {
            Self::Results
        } else if now < starts {
            Self::Registration
        } else if now < ends {
            Self::Running
        } else if now < voting_ends {
            Self::Voting
        } else {
            Self::Deliberation
        }
    }

    /// Stable name, for the page.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Registration => "Registration",
            Self::Running => "Running",
            Self::Voting => "Voting",
            Self::Deliberation => "Deliberation",
            Self::Results => "Results",
        }
    }

    /// Teams can still form and change.
    #[must_use]
    pub const fn teams_open(self) -> bool {
        matches!(self, Self::Registration | Self::Running)
    }

    /// The theme is shown and work can be handed in.
    #[must_use]
    pub const fn submissions_open(self) -> bool {
        matches!(self, Self::Running)
    }

    /// The theme is visible to everybody.
    #[must_use]
    pub const fn theme_revealed(self) -> bool {
        !matches!(self, Self::Registration)
    }
}

/// Games a voter must rate for their votes to count, so that nobody decides
/// a jam by scoring only their friends. Fewer when fewer can be rated.
pub const MIN_RATED_GAMES: usize = 3;

/// How a category is decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CategoryKind {
    /// Scored by the jury and by the votes.
    Judged,
    /// Worked out from the judged categories, by weight.
    Overall,
    /// Scored by the votes alone.
    Public,
}

impl CategoryKind {
    /// Stable name, as stored.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Judged => "Judged",
            Self::Overall => "Overall",
            Self::Public => "Public",
        }
    }

    /// Read back a stored name; anything else is an ordinary category.
    #[must_use]
    pub fn parse(s: &str) -> Self {
        match s {
            "Overall" => Self::Overall,
            "Public" => Self::Public,
            _ => Self::Judged,
        }
    }

    /// The kind a new category gets from the name the Bureau typed.
    #[must_use]
    pub fn of_name(name: &str) -> Self {
        let name = name.trim().to_lowercase();
        if name == "meilleur jeu" {
            Self::Overall
        } else if name.starts_with("coup de cœur") || name.starts_with("coup de coeur") {
            Self::Public
        } else {
            Self::Judged
        }
    }
}

/// What to look at in a category, so that every voter scores the same thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Guide {
    /// The question to ask oneself.
    pub question: &'static str,
    /// What to look at, and how much it weighs in the score (percent).
    pub criteria: &'static [(&'static str, u8)],
    /// What not to hold against, or credit to, a game.
    pub beware: &'static str,
}

/// The guide of a category, by its name.
#[must_use]
pub fn guide(category: &str) -> Option<Guide> {
    Some(match category.trim().to_lowercase().as_str() {
        "originalité" => Guide {
            question: "Le jeu prend-il le thème d'une façon à laquelle tu n'avais pas pensé ?",
            criteria: &[("le thème se vit en jouant, pas seulement dans le titre", 40), ("une idée ou une mécanique inattendue", 40), ("l'idée est tenue jusqu'au bout", 20)],
            beware: "Un jeu simple peut être très original. Ne juge pas ici s'il est beau ou bien fini.",
        },
        "direction artistique" => Guide {
            question: "Le jeu a-t-il une identité, à l'image comme au son ?",
            criteria: &[("les images vont ensemble", 50), ("l'ambiance, musique et sons compris", 30), ("on lit bien ce qui se passe à l'écran", 20)],
            beware: "Les assets gratuits sont permis : juge leur choix et leur cohérence, pas qui les a dessinés.",
        },
        "gameplay" => Guide {
            question: "As-tu pris du plaisir à jouer, manette ou clavier en main ?",
            criteria: &[("le plaisir de jouer et l'envie de recommencer", 40), ("on comprend quoi faire en 30 secondes", 30), ("une difficulté juste et des contrôles qui répondent", 30)],
            beware: "Ne juge pas ici les graphismes ni la durée.",
        },
        "finition" => Guide {
            question: "Le jeu est-il complet et solide, de l'écran de départ à la fin ?",
            criteria: &[("pas de bug qui bloque la partie", 40), ("un début, une fin, environ 5 minutes", 40), ("sons, menus et textes soignés", 20)],
            beware: "Un petit jeu terminé vaut mieux qu'un grand jeu inachevé.",
        },
        "son et musique" => Guide {
            question: "Le son ajoute-t-il quelque chose au jeu ?",
            criteria: &[("il va avec l'ambiance", 50), ("il répond à ce que fait le joueur", 30), ("il est bien dosé", 20)],
            beware: "Les sons gratuits sont permis : juge leur choix et leur place.",
        },
        name if CategoryKind::of_name(name) == CategoryKind::Public => Guide {
            question: "Quel jeu as-tu envie de relancer, ou de montrer à quelqu'un ?",
            criteria: &[],
            beware: "Pas de critère : c'est ton ressenti, même si le jeu a des défauts.",
        },
        _ => return None,
    })
}

/// What each score means, the same in every category.
pub const SCALE: [(u8, &str, &str); 5] = [
    (1, "raté", "presque rien de ce qu'on juge ici n'est là"),
    (2, "fragile", "l'intention est là, mais ça ne marche pas encore"),
    (3, "correct", "ça marche, sans surprendre : c'est déjà une bonne note"),
    (4, "très bon", "réussi, avec un vrai point fort"),
    (5, "marquant", "tu t'en souviendras : à garder pour les meilleurs"),
];

/// The category that makes a champion: "Meilleur jeu", or any whose reward
/// promises the badge.
#[must_use]
pub fn crowns_champion(category: &str, reward: Option<&str>) -> bool {
    category.trim().to_lowercase() == "meilleur jeu"
        || reward.is_some_and(|r| r.to_lowercase().contains("champion de la jam"))
}

/// One vote: a score out of 5 given to one game in one category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Vote {
    /// The voter sits on the special jury.
    pub jury: bool,
    /// 1 to 5.
    pub score: u8,
}

/// A game's standing in one category.
#[derive(Debug, Clone, PartialEq)]
pub struct Standing<T> {
    /// Which game.
    pub entry: T,
    /// Jury average out of 5, if the jury voted.
    pub jury: Option<f64>,
    /// Members' average out of 5, if members voted.
    pub members: Option<f64>,
    /// The mean of the two available averages, out of 5, less any
    /// penalty.
    pub score: Option<f64>,
    /// Votes cast.
    pub votes: usize,
    /// Percent taken off the score for a late game, 0 when on time.
    pub penalty: u8,
}

impl<T> Standing<T> {
    /// The same standing with `percent` taken off its score.
    #[must_use]
    pub fn penalised(mut self, percent: u8) -> Self {
        let percent = percent.min(100);
        self.score = self.score.map(|s| s * (1.0 - f64::from(percent) / 100.0));
        self.penalty = percent;
        self
    }
}

fn average(scores: impl Iterator<Item = u8>) -> Option<f64> {
    let (sum, n) = scores.fold((0_u32, 0_u32), |(s, n), x| (s + u32::from(x), n + 1));
    (n > 0).then(|| f64::from(sum) / f64::from(n))
}

/// Score one game in one category from its votes.
#[must_use]
pub fn standing<T>(entry: T, votes: &[Vote]) -> Standing<T> {
    let jury = average(votes.iter().filter(|v| v.jury).map(|v| v.score));
    let members = average(votes.iter().filter(|v| !v.jury).map(|v| v.score));
    Standing { entry, jury, members, score: mean(jury, members), votes: votes.len(), penalty: 0 }
}

/// What one judged category brings to the overall score of a game.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    /// Jury average, if it voted.
    pub jury: Option<f64>,
    /// Members' average, if they voted.
    pub members: Option<f64>,
    /// The category's weight.
    pub weight: u16,
    /// Votes cast.
    pub votes: usize,
}

/// A game's standing in the overall category: each group's averages in the
/// judged categories, weighted, then the mean of the two. All weights at
/// zero count the same.
#[must_use]
pub fn overall<T>(entry: T, parts: &[Part]) -> Standing<T> {
    let flat = parts.iter().all(|p| p.weight == 0);
    let weighted = |pick: fn(&Part) -> Option<f64>| {
        let (sum, weights) = parts.iter().fold((0.0, 0.0), |(s, w), p| match pick(p) {
            Some(score) => {
                let weight = if flat { 1.0 } else { f64::from(p.weight) };
                (score.mul_add(weight, s), w + weight)
            }
            None => (s, w),
        });
        (weights > 0.0).then(|| sum / weights)
    };
    let (jury, members) = (weighted(|p| p.jury), weighted(|p| p.members));
    let votes = parts.iter().map(|p| p.votes).sum();
    Standing { entry, jury, members, score: mean(jury, members), votes, penalty: 0 }
}

const fn mean(jury: Option<f64>, members: Option<f64>) -> Option<f64> {
    match (jury, members) {
        (Some(j), Some(m)) => Some((j + m) / 2.0),
        (Some(x), None) | (None, Some(x)) => Some(x),
        (None, None) => None,
    }
}

/// Rank the games of one category, best first. `entries` are in the order
/// they were handed in, which breaks the last ties. Games nobody voted for
/// come last and cannot win.
#[must_use]
pub fn rank<T: Clone>(entries: &[(T, Vec<Vote>)]) -> Vec<Standing<T>> {
    order(entries.iter().map(|(e, votes)| standing(e.clone(), votes)).collect())
}

/// Put standings in order, best first; given in the order the games were
/// handed in.
#[must_use]
pub fn order<T>(standings: Vec<Standing<T>>) -> Vec<Standing<T>> {
    let mut standings: Vec<(usize, Standing<T>)> = standings.into_iter().enumerate().collect();
    standings.sort_by(|(ia, a), (ib, b)| {
        b.score
            .unwrap_or(-1.0)
            .total_cmp(&a.score.unwrap_or(-1.0))
            .then(b.votes.cmp(&a.votes))
            .then(ia.cmp(ib))
    });
    standings.into_iter().map(|(_, s)| s).collect()
}

/// The winner of a category, if anybody voted at all.
#[must_use]
pub fn winner<T: Clone>(entries: &[(T, Vec<Vote>)]) -> Option<T> {
    rank(entries).into_iter().find(|s| s.score.is_some()).map(|s| s.entry)
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn jury(score: u8) -> Vote {
        Vote { jury: true, score }
    }
    const fn member(score: u8) -> Vote {
        Vote { jury: false, score }
    }

    #[test]
    fn phases_follow_the_dates() {
        assert_eq!(Phase::at(0, 10, 20, 30, false), Phase::Registration);
        assert_eq!(Phase::at(10, 10, 20, 30, false), Phase::Running);
        assert_eq!(Phase::at(20, 10, 20, 30, false), Phase::Voting);
        assert_eq!(Phase::at(30, 10, 20, 30, false), Phase::Deliberation);
        assert_eq!(Phase::at(5, 10, 20, 30, true), Phase::Results);
        assert!(!Phase::Registration.theme_revealed());
        assert!(Phase::Running.submissions_open() && Phase::Running.teams_open());
        assert!(!Phase::Voting.teams_open());
    }

    #[test]
    fn a_late_game_loses_its_share() {
        let s = standing("a", &[Vote { jury: true, score: 5 }, Vote { jury: false, score: 3 }]).penalised(10);
        assert!((s.score.unwrap() - 3.6).abs() < 1e-9);
        assert_eq!((s.jury, s.members, s.penalty), (Some(5.0), Some(3.0), 10));
        let late = standing("late", &[Vote { jury: false, score: 5 }]).penalised(10);
        let on_time = standing("on time", &[Vote { jury: false, score: 4 }]);
        assert_eq!(order(vec![on_time, late])[0].entry, "late");
        assert_eq!(standing::<&str>("a", &[]).penalised(10).score, None);
    }

    #[test]
    fn the_overall_score_weighs_each_category() {
        let part = |jury, members, weight, votes| Part { jury, members, weight, votes };
        // Jury 5 and 3 at 35/20, votes 4 and 2.
        let s = overall("a", &[part(Some(5.0), Some(4.0), 35, 3), part(Some(3.0), Some(2.0), 20, 3)]);
        assert!((s.jury.unwrap() - 235.0 / 55.0).abs() < 1e-9);
        assert!((s.score.unwrap() - (235.0 / 55.0 + 180.0 / 55.0) / 2.0).abs() < 1e-9);
        assert_eq!(s.votes, 6);
        // No jury: the votes decide. Weights all at zero count the same.
        assert_eq!(overall("a", &[part(None, Some(4.0), 0, 1), part(None, Some(2.0), 0, 1)]).score, Some(3.0));
        assert_eq!(overall::<&str>("a", &[part(None, None, 35, 0)]).score, None);
    }

    #[test]
    fn every_guide_adds_up() {
        for name in ["Originalité", "Direction artistique", "Gameplay", "Finition", "Son et musique"] {
            let total: u8 = guide(name).unwrap().criteria.iter().map(|c| c.1).sum();
            assert_eq!(total, 100, "{name}");
        }
        assert!(guide("Coup de cœur du public").is_some());
        assert!(guide("Autre chose").is_none());
    }

    #[test]
    fn a_name_tells_the_kind() {
        assert_eq!(CategoryKind::of_name(" Meilleur jeu "), CategoryKind::Overall);
        assert_eq!(CategoryKind::of_name("Coup de cœur du public"), CategoryKind::Public);
        assert_eq!(CategoryKind::of_name("Gameplay"), CategoryKind::Judged);
        for k in [CategoryKind::Judged, CategoryKind::Overall, CategoryKind::Public] {
            assert_eq!(CategoryKind::parse(k.as_str()), k);
        }
    }

    #[test]
    fn the_best_game_makes_a_champion() {
        assert!(crowns_champion("Meilleur jeu", None));
        assert!(crowns_champion("Grand prix", Some("Badge Champion de la Jam")));
        assert!(!crowns_champion("Gameplay", Some("Badge Vainqueur de Jam")));
    }

    #[test]
    fn jury_and_members_weigh_half_each() {
        // Jury 5, members 3 → 4, however many members voted.
        let s = standing("a", &[jury(5), member(3), member(3), member(3)]);
        assert_eq!(s.score, Some(4.0));
        assert_eq!(s.jury, Some(5.0));
        assert_eq!(s.members, Some(3.0));
    }

    #[test]
    fn a_silent_group_is_left_out_not_counted_as_zero() {
        assert_eq!(standing("a", &[member(4), member(2)]).score, Some(3.0));
        assert_eq!(standing("a", &[jury(5)]).score, Some(5.0));
        assert_eq!(standing::<&str>("a", &[]).score, None);
    }

    #[test]
    fn the_best_score_wins_then_more_votes_then_first_handed_in() {
        let entries = vec![
            ("first", vec![member(4)]),
            ("second", vec![member(4), member(4)]),
            ("third", vec![jury(5), member(5)]),
        ];
        assert_eq!(winner(&entries), Some("third"));
        let tied = vec![("first", vec![member(4)]), ("second", vec![member(4), member(4)])];
        assert_eq!(winner(&tied), Some("second"));
        let level = vec![("first", vec![member(3)]), ("second", vec![member(3)])];
        assert_eq!(winner(&level), Some("first"));
    }

    #[test]
    fn nobody_wins_a_category_nobody_voted_in() {
        let entries: Vec<(&str, Vec<Vote>)> = vec![("a", vec![]), ("b", vec![])];
        assert_eq!(winner(&entries), None);
    }
}
