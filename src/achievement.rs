use crate::curion::{Category, Rarity};
use crate::i18n::Language;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// 実績ID
pub type AchievementId = String;

/// 実績の種類
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AchievementType {
    /// 総数マイルストーン
    TotalCount(usize),

    /// レアリティ別収集
    RarityCount { rarity: Rarity, count: usize },

    /// カテゴリ別コンプリート
    CategoryComplete(Category),

    /// カテゴリ別収集数
    CategoryCount { category: Category, count: usize },

    /// 連続ログイン
    ConsecutiveLogin(usize),

    /// プレイ時間（分）
    PlayTime(usize),

    /// 特定名詞の収集
    SpecificNoun { noun: String, count: usize },

    /// 全カテゴリコンプリート
    AllCategoriesComplete,

    /// コンボ系（連続でレア以上）
    LuckyStreak(usize),

    /// 時間内獲得数
    HourlyAcquisition(usize),
}

/// 実績定義
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Achievement {
    pub id: AchievementId,
    pub name: String,
    pub description: String,
    /// Issue #71 Phase 4: 英語版実績名。空文字なら `name` (JA) にフォールバック。
    #[serde(default)]
    pub name_en: String,
    /// Issue #71 Phase 4: 英語版説明。空文字なら `description` (JA) にフォールバック。
    #[serde(default)]
    pub description_en: String,
    pub achievement_type: AchievementType,
    pub reward_xp: u32,
    pub reward_title: Option<String>,
    /// Issue #71 Phase 4: 英語版称号。`None` なら `reward_title` を返す。
    #[serde(default)]
    pub reward_title_en: Option<String>,
    pub icon: String,
}

impl Achievement {
    pub fn new(
        id: String,
        name: String,
        description: String,
        achievement_type: AchievementType,
        reward_xp: u32,
        reward_title: Option<String>,
        icon: String,
    ) -> Self {
        Self {
            id,
            name,
            description,
            name_en: String::new(),
            description_en: String::new(),
            achievement_type,
            reward_xp,
            reward_title,
            reward_title_en: None,
            icon,
        }
    }

    /// Issue #71 Phase 4: 英語訳を後付けする builder。
    ///
    /// 既存の `Achievement::new` を変えずに `.with_en(...)` で英訳を流し込めるので、
    /// `register_default_achievements` の各登録が縦並びのまま読める。
    pub fn with_en(
        mut self,
        name_en: impl Into<String>,
        description_en: impl Into<String>,
        reward_title_en: Option<String>,
    ) -> Self {
        self.name_en = name_en.into();
        self.description_en = description_en.into();
        self.reward_title_en = reward_title_en;
        self
    }

    /// Issue #71 Phase 4: 言語別の実績名。`name_en` が空なら JA にフォールバック。
    pub fn name_for(&self, lang: Language) -> &str {
        match lang {
            Language::Ja => &self.name,
            Language::En => {
                if self.name_en.is_empty() {
                    &self.name
                } else {
                    &self.name_en
                }
            }
        }
    }

    /// Issue #71 Phase 4: 言語別の説明文。`description_en` が空なら JA にフォールバック。
    pub fn description_for(&self, lang: Language) -> &str {
        match lang {
            Language::Ja => &self.description,
            Language::En => {
                if self.description_en.is_empty() {
                    &self.description
                } else {
                    &self.description_en
                }
            }
        }
    }

    /// Issue #71 Phase 4: 言語別の称号。`reward_title_en` が None なら JA にフォールバック。
    pub fn reward_title_for(&self, lang: Language) -> Option<&str> {
        match lang {
            Language::Ja => self.reward_title.as_deref(),
            Language::En => self
                .reward_title_en
                .as_deref()
                .or(self.reward_title.as_deref()),
        }
    }
}

/// 実績の進捗状態
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AchievementProgress {
    pub achievement_id: AchievementId,
    pub current: usize,
    pub target: usize,
    pub unlocked: bool,
    pub claimed: bool,
    pub unlocked_at: Option<chrono::DateTime<chrono::Utc>>,
}

impl AchievementProgress {
    pub fn new(achievement_id: AchievementId, target: usize) -> Self {
        Self {
            achievement_id,
            current: 0,
            target,
            unlocked: false,
            claimed: false,
            unlocked_at: None,
        }
    }

    /// 進捗率を計算（0.0〜1.0以上）
    pub fn progress_ratio(&self) -> f64 {
        if self.target == 0 {
            return 1.0;
        }
        (self.current as f64) / (self.target as f64)
    }

    /// 進捗率（%）
    pub fn progress_percentage(&self) -> usize {
        ((self.progress_ratio() * 100.0) as usize).min(9999)
    }

    /// 残り数
    pub fn remaining(&self) -> usize {
        self.target.saturating_sub(self.current)
    }

    /// 達成可能かチェック
    pub fn is_achievable(&self) -> bool {
        self.current >= self.target && !self.unlocked
    }

    /// 進捗を更新
    pub fn update_progress(&mut self, current: usize) {
        self.current = current;
        if self.current >= self.target && !self.unlocked {
            self.unlocked = true;
            self.unlocked_at = Some(chrono::Utc::now());
        }
    }

    /// 報酬を受け取る
    pub fn claim_reward(&mut self) -> bool {
        if self.unlocked && !self.claimed {
            self.claimed = true;
            true
        } else {
            false
        }
    }
}

/// 実績マネージャー
#[derive(Debug)]
pub struct AchievementManager {
    achievements: HashMap<AchievementId, Achievement>,
    progress: HashMap<AchievementId, AchievementProgress>,
}

impl AchievementManager {
    pub fn new() -> Self {
        let mut manager = Self {
            achievements: HashMap::new(),
            progress: HashMap::new(),
        };

        manager.register_default_achievements();
        manager
    }

    /// デフォルトの実績を登録
    fn register_default_achievements(&mut self) {
        // Issue #32 きりの悪い数字設計:
        //   旧 [10, 50, 100, 250, 500, 1000] (キリのいい所で切り上げたくなる)
        //   新 [10, 27, 51, 103, 247, 501, 1001] (= わざと割り切れない)
        //
        // 後方互換: 実績進捗は `HashMap<AchievementId, Progress>` で管理されており、
        //   - 古いセーブに残った `total_50` などの ID は次回起動で再評価されず放置 (実害なし)
        //   - 新規 ID (`total_27` 等) は空 Progress として `register_default_achievements`
        //     から作られ、現在の `total_acquired` で再計算される
        //   - つまりマイグレーション不要。旧解除済みフラグは無視されて未解放扱いに戻るが、
        //     現在の所持数で再達成される (詳細は docs/spec.md 参照)。
        let total_thresholds = [10, 27, 51, 103, 247, 501, 1001];
        for (idx, &count) in total_thresholds.iter().enumerate() {
            self.register_achievement(
                Achievement::new(
                    format!("total_{count}"),
                    format!("コレクター Lv.{}", idx + 1),
                    format!("{count}個のキュリオンを集める"),
                    AchievementType::TotalCount(count),
                    count as u32 * 10,
                    if count >= 1001 {
                        Some("伝説のコレクター".to_string())
                    } else {
                        None
                    },
                    if count >= 1001 {
                        "👑"
                    } else if count >= 501 {
                        "💎"
                    } else {
                        "📦"
                    }
                    .to_string(),
                )
                .with_en(
                    format!("Collector Lv.{}", idx + 1),
                    format!("Collect {count} curions"),
                    if count >= 1001 {
                        Some("Legendary Collector".to_string())
                    } else {
                        None
                    },
                ),
            );
        }

        // レアリティ別 (Issue #32: 旧 [10,50,100]/[5,25,50]/[1,5,10,50,100] を非線形に)
        for (rarity, counts) in [
            (Rarity::Rare, vec![10, 47, 103]),
            (Rarity::Epic, vec![5, 23, 51]),
            (Rarity::Legendary, vec![1, 7, 23, 47, 101]),
        ] {
            for count in counts {
                let reward_title_en = if count >= 101 && rarity == Rarity::Legendary {
                    Some("Mythical Collector".to_string())
                } else if count == 1 && rarity == Rarity::Legendary {
                    Some("Legendary Hunter".to_string())
                } else {
                    None
                };
                self.register_achievement(
                    Achievement::new(
                        format!("{rarity:?}_{count}").to_lowercase(),
                        format!("{rarity:?} ハンター {count}"),
                        format!("{rarity:?}を{count}個集める"),
                        AchievementType::RarityCount { rarity, count },
                        count as u32
                            * match rarity {
                                Rarity::Rare => 15,
                                Rarity::Epic => 30,
                                Rarity::Legendary => 100,
                                _ => 10,
                            },
                        if count >= 101 && rarity == Rarity::Legendary {
                            Some("神話の収集家".to_string())
                        } else if count == 1 && rarity == Rarity::Legendary {
                            Some("伝説のハンター".to_string())
                        } else {
                            None
                        },
                        match rarity {
                            Rarity::Legendary => "⭐",
                            Rarity::Epic => "💜",
                            Rarity::Rare => "💙",
                            _ => "⚪",
                        }
                        .to_string(),
                    )
                    .with_en(
                        format!("{} Hunter {count}", rarity.display(Language::En)),
                        format!("Collect {count} {} curions", rarity.display(Language::En)),
                        reward_title_en,
                    ),
                );
            }
        }

        // カテゴリ別コンプリート
        for category in [
            Category::Animal,
            Category::Plant,
            Category::Color,
            Category::Object,
            Category::Concept,
            Category::Element,
            Category::Food,
            Category::Phenomenon,
            Category::Abstract,
        ] {
            let cat_en = category.display(Language::En);
            self.register_achievement(
                Achievement::new(
                    format!("complete_{category:?}").to_lowercase(),
                    format!("{}マスター", category.as_str()),
                    format!("{}カテゴリを全種コンプリート", category.as_str()),
                    AchievementType::CategoryComplete(category.clone()),
                    500,
                    Some(format!("{}の覇者", category.as_str())),
                    "🏆".to_string(),
                )
                .with_en(
                    format!("{cat_en} Master"),
                    format!("Complete the entire {cat_en} category"),
                    Some(format!("{cat_en} Overlord")),
                ),
            );
        }

        // 全カテゴリコンプリート
        self.register_achievement(
            Achievement::new(
                "all_categories".to_string(),
                "完璧主義者".to_string(),
                "全カテゴリをコンプリート".to_string(),
                AchievementType::AllCategoriesComplete,
                5000,
                Some("完全なる収集家".to_string()),
                "👑".to_string(),
            )
            .with_en(
                "Perfectionist",
                "Complete all categories",
                Some("Perfect Collector".to_string()),
            ),
        );

        // 連続ログイン (Issue #32: 30 → 33, 100 → 101 で「あと一日」感を残す)
        for days in [3, 7, 14, 33, 101] {
            self.register_achievement(
                Achievement::new(
                    format!("login_{days}"),
                    format!("継続は力なり {days}"),
                    format!("{days}日連続ログイン"),
                    AchievementType::ConsecutiveLogin(days),
                    days as u32 * 50,
                    if days >= 101 {
                        Some("不屈の意志".to_string())
                    } else {
                        None
                    },
                    "🔥".to_string(),
                )
                .with_en(
                    format!("Persistence Is Power — {days} days"),
                    format!("Log in for {days} consecutive days"),
                    if days >= 101 {
                        Some("Unyielding Will".to_string())
                    } else {
                        None
                    },
                ),
            );
        }

        // プレイ時間 (Issue #32: 50 → 47, 100 → 103, 500 → 503)
        for hours in [1, 11, 47, 103, 503] {
            self.register_achievement(
                Achievement::new(
                    format!("playtime_{hours}"),
                    format!("ベテラン {hours}"),
                    format!("{hours}時間プレイ"),
                    AchievementType::PlayTime(hours * 60),
                    hours as u32 * 20,
                    if hours >= 503 {
                        Some("時間の支配者".to_string())
                    } else {
                        None
                    },
                    "⏰".to_string(),
                )
                .with_en(
                    format!("Veteran — {hours}h"),
                    format!("Play for {hours} hours"),
                    if hours >= 503 {
                        Some("Master of Time".to_string())
                    } else {
                        None
                    },
                ),
            );
        }

        // 特殊実績
        self.register_achievement(
            Achievement::new(
                "golden_fever".to_string(),
                "黄金狂".to_string(),
                "金のキュリオンを10個集める".to_string(),
                AchievementType::SpecificNoun {
                    noun: "金".to_string(),
                    count: 10,
                },
                1000,
                Some("錬金術師".to_string()),
                "🥇".to_string(),
            )
            .with_en(
                "Gold Fever",
                "Collect 10 gold curions",
                Some("Alchemist".to_string()),
            ),
        );

        self.register_achievement(
            Achievement::new(
                "dragon_master".to_string(),
                "龍の化身".to_string(),
                "龍のキュリオンを5個集める".to_string(),
                AchievementType::SpecificNoun {
                    noun: "龍".to_string(),
                    count: 5,
                },
                800,
                Some("龍使い".to_string()),
                "🐉".to_string(),
            )
            .with_en(
                "Dragon Incarnate",
                "Collect 5 dragon curions",
                Some("Dragon Master".to_string()),
            ),
        );
    }

    /// 実績を登録
    fn register_achievement(&mut self, achievement: Achievement) {
        let target = self.get_achievement_target(&achievement.achievement_type);
        let progress = AchievementProgress::new(achievement.id.clone(), target);

        self.progress.insert(achievement.id.clone(), progress);
        self.achievements
            .insert(achievement.id.clone(), achievement);
    }

    /// 実績のターゲット値を取得
    fn get_achievement_target(&self, achievement_type: &AchievementType) -> usize {
        match achievement_type {
            AchievementType::TotalCount(n) => *n,
            AchievementType::RarityCount { count, .. } => *count,
            AchievementType::CategoryComplete(_) => 1,
            AchievementType::CategoryCount { count, .. } => *count,
            AchievementType::ConsecutiveLogin(n) => *n,
            AchievementType::PlayTime(n) => *n,
            AchievementType::SpecificNoun { count, .. } => *count,
            AchievementType::AllCategoriesComplete => 1,
            AchievementType::LuckyStreak(n) => *n,
            AchievementType::HourlyAcquisition(n) => *n,
        }
    }

    /// 全実績を取得
    pub fn get_all_achievements(&self) -> Vec<&Achievement> {
        self.achievements.values().collect()
    }

    /// 実績の進捗を取得
    pub fn get_progress(&self, achievement_id: &str) -> Option<&AchievementProgress> {
        self.progress.get(achievement_id)
    }

    /// 実績の進捗を取得（可変）
    pub fn get_progress_mut(&mut self, achievement_id: &str) -> Option<&mut AchievementProgress> {
        self.progress.get_mut(achievement_id)
    }

    /// 達成可能な実績を取得（報酬受け取り可能）
    pub fn get_achievable(&self) -> Vec<(&Achievement, &AchievementProgress)> {
        self.achievements
            .iter()
            .filter_map(|(id, achievement)| {
                self.progress.get(id).and_then(|progress| {
                    if progress.is_achievable() {
                        Some((achievement, progress))
                    } else {
                        None
                    }
                })
            })
            .collect()
    }

    /// 進捗率でソートした実績リストを取得
    pub fn get_sorted_by_progress(&self) -> Vec<(&Achievement, &AchievementProgress)> {
        let mut list: Vec<_> = self
            .achievements
            .iter()
            .filter_map(|(id, achievement)| {
                self.progress
                    .get(id)
                    .map(|progress| (achievement, progress))
            })
            .collect();

        list.sort_by(|a, b| {
            b.1.progress_ratio()
                .partial_cmp(&a.1.progress_ratio())
                .unwrap()
        });

        list
    }

    /// 解除済み実績数を取得
    pub fn get_unlocked_count(&self) -> usize {
        self.progress.values().filter(|p| p.unlocked).count()
    }

    /// 全実績数を取得
    pub fn get_total_count(&self) -> usize {
        self.achievements.len()
    }

    /// 解除率を取得（%）
    pub fn get_unlock_percentage(&self) -> usize {
        if self.achievements.is_empty() {
            return 0;
        }
        (self.get_unlocked_count() * 100) / self.get_total_count()
    }
}

impl Default for AchievementManager {
    fn default() -> Self {
        Self::new()
    }
}

/// テスト専用: 任意の実績セットで Manager を組み立てる。
///
/// デフォルト実績には CategoryCount / LuckyStreak / HourlyAcquisition が
/// 含まれないため、`player.rs` 側の `refresh_achievement_progress` の
/// 振り分けテストがそれらも対象にできるよう、`#[cfg(test)]` 限定で公開する。
/// 本番コードからは使わない (判定ロジック本体は変更しない)。
#[cfg(test)]
impl AchievementManager {
    pub(crate) fn new_for_test(achievements: Vec<Achievement>) -> Self {
        let mut manager = Self {
            achievements: HashMap::new(),
            progress: HashMap::new(),
        };
        for achievement in achievements {
            manager.register_achievement(achievement);
        }
        manager
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Issue #71 Phase 4: `name_for(Ja)` は JA をそのまま返し、`name_for(En)` は
    /// 英訳 (空でなければ) を返す。
    #[test]
    fn test_achievement_name_for_lang() {
        let a = Achievement::new(
            "x".into(),
            "黄金狂".into(),
            "金のキュリオンを10個集める".into(),
            AchievementType::TotalCount(10),
            100,
            Some("錬金術師".into()),
            "🥇".into(),
        )
        .with_en(
            "Gold Fever",
            "Collect 10 gold curions",
            Some("Alchemist".into()),
        );

        assert_eq!(a.name_for(Language::Ja), "黄金狂");
        assert_eq!(a.name_for(Language::En), "Gold Fever");
        assert_eq!(
            a.description_for(Language::Ja),
            "金のキュリオンを10個集める"
        );
        assert_eq!(a.description_for(Language::En), "Collect 10 gold curions");
        assert_eq!(a.reward_title_for(Language::Ja), Some("錬金術師"));
        assert_eq!(a.reward_title_for(Language::En), Some("Alchemist"));
    }

    /// Issue #71 Phase 4: 英訳が空のレガシー実績は JA フォールバックする。
    #[test]
    fn test_achievement_fallbacks_when_en_empty() {
        let a = Achievement::new(
            "legacy".into(),
            "テスト".into(),
            "説明".into(),
            AchievementType::TotalCount(10),
            100,
            Some("称号".into()),
            "🏆".into(),
        );
        assert_eq!(a.name_for(Language::En), "テスト");
        assert_eq!(a.description_for(Language::En), "説明");
        assert_eq!(a.reward_title_for(Language::En), Some("称号"));
    }

    /// Issue #71 Phase 4: デフォルト実績 (全件) について name_en / description_en が
    /// 空でないことを確認する (= register_default_achievements が全件に EN を付けた)。
    #[test]
    fn test_default_achievements_all_have_en_translations() {
        let mgr = AchievementManager::new();
        for a in mgr.get_all_achievements() {
            assert!(!a.name_en.is_empty(), "{}: name_en empty", a.id);
            assert!(
                !a.description_en.is_empty(),
                "{}: description_en empty",
                a.id
            );
            assert_ne!(a.name_en, a.name, "{}: name_en equals JA name", a.id);
            // reward_title_en は reward_title がある実績だけチェック
            if a.reward_title.is_some() {
                assert!(
                    a.reward_title_en.is_some(),
                    "{}: reward_title_en missing while JA exists",
                    a.id
                );
            }
        }
    }

    // -----------------------------------------------------------------
    // Issue #91: 判定ロジックの境界テスト拡充
    //
    // 対象は achievement.rs に実在する判定だけ:
    //   - `get_achievement_target` (AchievementType → target の抽出)
    //   - `AchievementProgress` (update_progress / is_achievable /
    //     progress_ratio / progress_percentage / remaining / claim_reward)
    //   - `AchievementManager` (複数実績を同時に持ったときの独立性・集計)
    // 複合条件 (AND/OR) の AchievementType は現状存在しないので作らない。
    // 「複合」は、複数 rarity / category の実績が 1 つの Manager に共存し、
    // 互いに干渉せず判定されることとして検証する。
    // -----------------------------------------------------------------

    /// デフォルト実績を持たない空の Manager (テスト内では private フィールドに触れる)。
    fn empty_manager() -> AchievementManager {
        AchievementManager {
            achievements: std::collections::HashMap::new(),
            progress: std::collections::HashMap::new(),
        }
    }

    /// テスト用実績を 1 件登録する。
    fn register(manager: &mut AchievementManager, id: &str, ty: AchievementType) {
        manager.register_achievement(Achievement::new(
            id.to_string(),
            id.to_string(),
            id.to_string(),
            ty,
            0,
            None,
            "🧪".to_string(),
        ));
    }

    const ALL_CATEGORIES: [Category; 9] = [
        Category::Animal,
        Category::Plant,
        Category::Color,
        Category::Object,
        Category::Concept,
        Category::Element,
        Category::Food,
        Category::Phenomenon,
        Category::Abstract,
    ];

    const ALL_RARITIES: [Rarity; 4] = [
        Rarity::Common,
        Rarity::Rare,
        Rarity::Epic,
        Rarity::Legendary,
    ];

    #[test]
    fn test_target_for_total_count_boundaries() {
        let mgr = empty_manager();
        for n in [0usize, 1, 10, 27, 1001] {
            assert_eq!(
                mgr.get_achievement_target(&AchievementType::TotalCount(n)),
                n,
                "TotalCount({n}) の target はそのまま {n}"
            );
        }
    }

    #[test]
    fn test_target_for_rarity_count_for_every_rarity() {
        let mgr = empty_manager();
        // 同じ count なら rarity が違っても target は同じ (= rarity は一致条件、
        // target は count だけから決まる)。複数 rarity の組み合わせでここが
        // 混線すると、別 rarity の実績が誤って解除される。
        for rarity in ALL_RARITIES {
            assert_eq!(
                mgr.get_achievement_target(&AchievementType::RarityCount { rarity, count: 10 }),
                10,
                "RarityCount {{ rarity: {rarity:?}, count: 10 }} の target"
            );
        }
        // count 側の境界: 1 (最小の実績 legendary_1) と非線形の大きな値。
        for (rarity, count) in [
            (Rarity::Legendary, 1usize),
            (Rarity::Rare, 47),
            (Rarity::Epic, 51),
            (Rarity::Legendary, 101),
        ] {
            assert_eq!(
                mgr.get_achievement_target(&AchievementType::RarityCount { rarity, count }),
                count
            );
        }
        // 注: rarity の区別そのもの (Rare の収集が Epic 実績を進めないこと) は
        // 型の等価性ではなく判定の検証として、player.rs 側の
        // `refresh_achievement_progress` 振り分けテストで検証する。
    }

    #[test]
    fn test_target_for_category_count_and_complete_for_every_category() {
        let mgr = empty_manager();
        for category in ALL_CATEGORIES {
            assert_eq!(
                mgr.get_achievement_target(&AchievementType::CategoryCount {
                    category: category.clone(),
                    count: 7
                }),
                7,
                "CategoryCount {{ category: {category:?}, count: 7 }} の target"
            );
            // CategoryComplete はカテゴリによらず常に target = 1 (完了フラグ型)。
            assert_eq!(
                mgr.get_achievement_target(&AchievementType::CategoryComplete(category)),
                1
            );
        }
        assert_eq!(
            mgr.get_achievement_target(&AchievementType::AllCategoriesComplete),
            1
        );
        // 注: category の区別そのものは型の等価性ではなく判定の検証として、
        // player.rs 側の `refresh_achievement_progress` 振り分けテストで検証する。
    }

    #[test]
    fn test_target_for_remaining_achievement_types() {
        let mgr = empty_manager();
        assert_eq!(
            mgr.get_achievement_target(&AchievementType::ConsecutiveLogin(3)),
            3
        );
        assert_eq!(
            mgr.get_achievement_target(&AchievementType::ConsecutiveLogin(101)),
            101
        );
        assert_eq!(
            mgr.get_achievement_target(&AchievementType::PlayTime(60)),
            60
        );
        assert_eq!(
            mgr.get_achievement_target(&AchievementType::LuckyStreak(5)),
            5
        );
        assert_eq!(
            mgr.get_achievement_target(&AchievementType::HourlyAcquisition(20)),
            20
        );
        // SpecificNoun: target は count だけから決まり、noun は一致条件。
        assert_eq!(
            mgr.get_achievement_target(&AchievementType::SpecificNoun {
                noun: "金".to_string(),
                count: 10
            }),
            10
        );
        assert_eq!(
            mgr.get_achievement_target(&AchievementType::SpecificNoun {
                noun: "龍".to_string(),
                count: 10
            }),
            10,
            "noun が違っても count が同じなら target は同じ"
        );
        assert_eq!(
            mgr.get_achievement_target(&AchievementType::SpecificNoun {
                noun: "金".to_string(),
                count: 5
            }),
            5
        );
    }

    #[test]
    fn test_progress_unlocks_exactly_at_target() {
        let mut p = AchievementProgress::new("t".to_string(), 10);
        // 初期状態: 未達・未解除・未受取。
        assert_eq!(p.current, 0);
        assert!(!p.unlocked);
        assert!(!p.claimed);
        assert!(p.unlocked_at.is_none());
        assert!(!p.is_achievable());

        // target - 1 までは解除されない (境界の下側)。
        p.update_progress(0);
        assert!(!p.unlocked);
        p.update_progress(9);
        assert!(!p.unlocked, "target-1=9 では解除されない");
        assert!(p.unlocked_at.is_none());
        assert_eq!(p.remaining(), 1);
        assert!(!p.is_achievable());

        // target ちょうどで解除される (境界そのもの)。
        p.update_progress(10);
        assert!(p.unlocked, "target=10 ちょうどで解除される");
        assert!(p.unlocked_at.is_some());
        assert_eq!(p.remaining(), 0);
        // 解除済みは is_achievable ではない (= get_achievable の候補から外れる)。
        assert!(!p.is_achievable());
    }

    #[test]
    fn test_progress_over_target_and_decrease_does_not_relock() {
        let mut p = AchievementProgress::new("t".to_string(), 10);
        // target 超過でも解除される。
        p.update_progress(15);
        assert!(p.unlocked);
        assert_eq!(p.current, 15);
        let first_unlock_at = p.unlocked_at;

        // 解除後に current が target 未満へ下がっても解除は取り消されない
        // (update_progress は解除のラッチとして働く)。
        p.update_progress(3);
        assert!(p.unlocked, "一度解除されたら下がっても再ロックしない");
        assert_eq!(p.current, 3);
        assert_eq!(
            p.unlocked_at, first_unlock_at,
            "unlocked_at は最初の解除時刻のまま上書きされない"
        );
    }

    #[test]
    fn test_progress_target_zero_boundary() {
        // 【現行挙動を仕様として固定するテスト】挙動を変える意図はない。
        // target = 0 は現行仕様では「最初から達成済み扱い」:
        // ratio は 1.0 を返し、0 >= 0 で is_achievable / 解除が成立する。
        // 通常の実績登録で target = 0 は生じない退化ケースだが、将来 0 が
        // 紛れ込んだときに挙動が静かに変わらないよう、現行挙動をここで固定する。
        // もし target = 0 の扱いを変える場合は、本テストも仕様変更として
        // 意図的に書き換えること。
        let mut p = AchievementProgress::new("zero".to_string(), 0);
        assert_eq!(p.progress_ratio(), 1.0);
        assert_eq!(p.progress_percentage(), 100);
        assert_eq!(p.remaining(), 0);
        assert!(p.is_achievable(), "current=0, target=0 は達成可能");

        p.update_progress(0);
        assert!(p.unlocked, "update_progress(0) でも 0 >= 0 で解除される");
    }

    #[test]
    fn test_progress_ratio_and_percentage_boundaries() {
        let mut p = AchievementProgress::new("t".to_string(), 10);
        assert_eq!(p.progress_ratio(), 0.0);
        assert_eq!(p.progress_percentage(), 0);

        p.update_progress(5);
        assert_eq!(p.progress_ratio(), 0.5);
        assert_eq!(p.progress_percentage(), 50);

        p.update_progress(10);
        assert_eq!(p.progress_ratio(), 1.0);
        assert_eq!(p.progress_percentage(), 100);

        // 超過分は ratio / percentage にもそのまま出る (100% で丸めない)。
        p.update_progress(20);
        assert_eq!(p.progress_ratio(), 2.0);
        assert_eq!(p.progress_percentage(), 200);
        // remaining は saturating で 0 止まり (アンダーフローしない)。
        assert_eq!(p.remaining(), 0);

        // percentage だけは 9999 上限でキャップされる。
        let mut huge = AchievementProgress::new("huge".to_string(), 1);
        huge.update_progress(200);
        assert_eq!(huge.progress_percentage(), 9999);
    }

    #[test]
    fn test_progress_percentage_truncates_fraction() {
        // progress_percentage は (ratio * 100.0) as usize で小数部を切り捨てる。
        // 四捨五入ではないことを割り切れない比率で直接固定する。
        let mut p = AchievementProgress::new("t".to_string(), 3);
        p.update_progress(1);
        assert_eq!(p.progress_percentage(), 33, "1/3 は 33.33… → 切り捨てで 33");

        p.update_progress(2);
        assert_eq!(p.progress_percentage(), 66, "2/3 は 66.66… → 切り捨てで 66");

        // 1/6 = 16.66… も四捨五入の 17 ではなく 16 になる。
        let mut q = AchievementProgress::new("q".to_string(), 6);
        q.update_progress(1);
        assert_eq!(q.progress_percentage(), 16, "1/6 は切り捨てで 16");
    }

    #[test]
    fn test_is_achievable_window() {
        // is_achievable は「current >= target かつ未解除」のときだけ true。
        // update_progress を経ず current を直接置くことで、
        // 解除フラグと独立に境界を検証する。
        let mut p = AchievementProgress::new("t".to_string(), 10);
        p.current = 9;
        assert!(!p.is_achievable(), "target-1 は不可");
        p.current = 10;
        assert!(p.is_achievable(), "target ちょうどは可");
        p.current = 11;
        assert!(p.is_achievable(), "target 超過も可");
        p.unlocked = true;
        assert!(!p.is_achievable(), "解除済みは不可");
    }

    #[test]
    fn test_claim_reward_only_once_and_only_after_unlock() {
        let mut p = AchievementProgress::new("t".to_string(), 10);
        // 未解除では何度呼んでも受け取れず、claimed も立たない。
        assert!(!p.claim_reward());
        assert!(!p.claim_reward());
        assert!(!p.claimed);

        p.update_progress(10);
        assert!(p.claim_reward(), "解除後の初回だけ受け取れる");
        assert!(p.claimed);
        assert!(!p.claim_reward(), "2 回目は受け取れない");
    }

    #[test]
    fn test_default_achievements_count_targets_and_initial_state() {
        let mgr = AchievementManager::new();
        // 登録数の内訳: Total 7 + Rarity (3+3+5) + CategoryComplete 9
        //   + AllCategories 1 + Login 5 + PlayTime 5 + SpecificNoun 2 = 40。
        assert_eq!(mgr.get_total_count(), 40);
        assert_eq!(mgr.get_all_achievements().len(), 40);

        // ID ごとの target (登録時に get_achievement_target で決まる値)。
        let expected_targets: [(&str, usize); 14] = [
            ("total_10", 10),
            ("total_1001", 1001),
            ("rare_10", 10),
            ("epic_5", 5),
            ("legendary_1", 1),
            ("legendary_101", 101),
            ("complete_animal", 1),
            ("all_categories", 1),
            ("login_3", 3),
            ("login_101", 101),
            ("playtime_1", 60), // 1 時間 = 60 分で登録される
            ("playtime_503", 30180),
            ("golden_fever", 10), // SpecificNoun { noun: "金", count: 10 }
            ("dragon_master", 5), // SpecificNoun { noun: "龍", count: 5 }
        ];
        for (id, target) in expected_targets {
            let progress = mgr
                .get_progress(id)
                .unwrap_or_else(|| panic!("{id} が登録されていない"));
            assert_eq!(progress.target, target, "{id} の target");
            assert_eq!(progress.current, 0, "{id} の初期 current");
            assert!(!progress.unlocked, "{id} は初期状態で未解除");
        }
        // 全カテゴリ分の CategoryComplete が target=1 で揃っている。
        // ID は本番の組み立て式をなぞらず、期待する文字列をリテラルで書く
        // (組み立て式が変わればこのテストが落ちて気付けるように)。
        for id in [
            "complete_animal",
            "complete_plant",
            "complete_color",
            "complete_object",
            "complete_concept",
            "complete_element",
            "complete_food",
            "complete_phenomenon",
            "complete_abstract",
        ] {
            assert_eq!(
                mgr.get_progress(id).map(|p| p.target),
                Some(1),
                "{id} の target"
            );
        }
        // 存在しない ID は None。
        assert!(mgr.get_progress("no_such_achievement").is_none());

        // 初期状態の集計: 解除 0 件・0%・達成可能なし。
        assert_eq!(mgr.get_unlocked_count(), 0);
        assert_eq!(mgr.get_unlock_percentage(), 0);
        assert!(mgr.get_achievable().is_empty());
    }

    #[test]
    fn test_manager_multiple_rarity_and_category_progress_are_independent() {
        // 複数 rarity / category の実績が共存しても、1 件の進捗更新が
        // 他の実績へ漏れないことを固定する (複合条件を足すときの回帰防止)。
        let mut mgr = empty_manager();
        register(
            &mut mgr,
            "rare_10",
            AchievementType::RarityCount {
                rarity: Rarity::Rare,
                count: 10,
            },
        );
        register(
            &mut mgr,
            "epic_10",
            AchievementType::RarityCount {
                rarity: Rarity::Epic,
                count: 10,
            },
        );
        register(
            &mut mgr,
            "animal_5",
            AchievementType::CategoryCount {
                category: Category::Animal,
                count: 5,
            },
        );
        register(
            &mut mgr,
            "plant_5",
            AchievementType::CategoryCount {
                category: Category::Plant,
                count: 5,
            },
        );
        register(
            &mut mgr,
            "complete_animal",
            AchievementType::CategoryComplete(Category::Animal),
        );
        register(&mut mgr, "total_10", AchievementType::TotalCount(10));
        assert_eq!(mgr.get_total_count(), 6);

        // Rare だけを target まで進める: Epic / category 系は一切動かない。
        mgr.get_progress_mut("rare_10").unwrap().update_progress(10);
        assert!(mgr.get_progress("rare_10").unwrap().unlocked);
        assert_eq!(mgr.get_progress("epic_10").unwrap().current, 0);
        assert!(!mgr.get_progress("epic_10").unwrap().unlocked);
        assert_eq!(mgr.get_unlocked_count(), 1);

        // Animal の CategoryCount を進めても Plant は動かず、
        // 同じ Animal でも CategoryComplete (別実績) は連動しない。
        mgr.get_progress_mut("animal_5").unwrap().update_progress(5);
        assert!(mgr.get_progress("animal_5").unwrap().unlocked);
        assert_eq!(mgr.get_progress("plant_5").unwrap().current, 0);
        assert!(
            !mgr.get_progress("complete_animal").unwrap().unlocked,
            "CategoryCount の達成は CategoryComplete を解除しない"
        );
        assert_eq!(mgr.get_unlocked_count(), 2);
        // 2 / 6 件解除 = 33% (整数除算で切り捨て)。
        assert_eq!(mgr.get_unlock_percentage(), 33);
    }

    #[test]
    fn test_manager_get_achievable_reflects_boundary_and_unlock_transition() {
        let mut mgr = empty_manager();
        register(&mut mgr, "a", AchievementType::TotalCount(10));
        register(&mut mgr, "b", AchievementType::TotalCount(10));
        register(&mut mgr, "c", AchievementType::TotalCount(10));

        // a は target ちょうど、b は target-1、c は target 超過を
        // 「未解除のまま」置く (= refresh 前の状態を再現)。
        mgr.get_progress_mut("a").unwrap().current = 10;
        mgr.get_progress_mut("b").unwrap().current = 9;
        mgr.get_progress_mut("c").unwrap().current = 11;

        let mut achievable_ids: Vec<&str> = mgr
            .get_achievable()
            .iter()
            .map(|(a, _)| a.id.as_str())
            .collect();
        achievable_ids.sort_unstable();
        assert_eq!(
            achievable_ids,
            vec!["a", "c"],
            "target 到達かつ未解除のものだけが達成可能になる"
        );

        // a を update_progress で正式に解除すると候補から外れる。
        mgr.get_progress_mut("a").unwrap().update_progress(10);
        let remaining_ids: Vec<&str> = mgr
            .get_achievable()
            .iter()
            .map(|(a, _)| a.id.as_str())
            .collect();
        assert_eq!(remaining_ids, vec!["c"]);
    }

    #[test]
    fn test_manager_unlock_percentage_boundaries() {
        // 空の Manager は 0% (ゼロ除算しない)。
        let empty = empty_manager();
        assert_eq!(empty.get_total_count(), 0);
        assert_eq!(empty.get_unlocked_count(), 0);
        assert_eq!(empty.get_unlock_percentage(), 0);

        let mut mgr = empty_manager();
        register(&mut mgr, "a", AchievementType::TotalCount(1));
        register(&mut mgr, "b", AchievementType::TotalCount(1));
        register(&mut mgr, "c", AchievementType::TotalCount(1));
        assert_eq!(mgr.get_unlock_percentage(), 0);

        mgr.get_progress_mut("a").unwrap().update_progress(1);
        assert_eq!(mgr.get_unlock_percentage(), 33, "1/3 は切り捨てで 33%");
        mgr.get_progress_mut("b").unwrap().update_progress(1);
        mgr.get_progress_mut("c").unwrap().update_progress(1);
        assert_eq!(mgr.get_unlock_percentage(), 100);
    }

    #[test]
    fn test_manager_sorted_by_progress_descending() {
        let mut mgr = empty_manager();
        register(&mut mgr, "zero", AchievementType::TotalCount(10));
        register(&mut mgr, "half", AchievementType::TotalCount(10));
        register(&mut mgr, "full", AchievementType::TotalCount(10));
        mgr.get_progress_mut("half").unwrap().current = 5;
        mgr.get_progress_mut("full").unwrap().current = 10;

        let order: Vec<&str> = mgr
            .get_sorted_by_progress()
            .iter()
            .map(|(a, _)| a.id.as_str())
            .collect();
        assert_eq!(order, vec!["full", "half", "zero"]);
    }

    #[test]
    fn test_register_duplicate_id_replaces_and_resets_progress() {
        // 同じ ID の再登録は上書きされ、進捗は新しい target で作り直される。
        // デフォルト登録の ID 衝突が起きたときに静かに混ざらないための固定。
        let mut mgr = empty_manager();
        register(&mut mgr, "dup", AchievementType::TotalCount(10));
        mgr.get_progress_mut("dup").unwrap().update_progress(10);
        assert!(mgr.get_progress("dup").unwrap().unlocked);

        register(&mut mgr, "dup", AchievementType::TotalCount(25));
        assert_eq!(mgr.get_total_count(), 1, "件数は増えない");
        let p = mgr.get_progress("dup").unwrap();
        assert_eq!(p.target, 25);
        assert_eq!(p.current, 0, "進捗はリセットされる");
        assert!(!p.unlocked);
    }
}
