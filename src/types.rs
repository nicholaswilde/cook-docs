use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

pub const DEFAULT_IMAGE_QUALITY: u8 = 80;
pub const DEFAULT_NOTE_STYLE: &str = "section";

fn default_note_style() -> String {
    DEFAULT_NOTE_STYLE.to_string()
}

fn is_zero_usize(v: &usize) -> bool {
    *v == 0
}

fn default_image_quality() -> u8 {
    DEFAULT_IMAGE_QUALITY
}

fn is_default_image_quality(q: &u8) -> bool {
    *q == DEFAULT_IMAGE_QUALITY
}

#[derive(Deserialize)]
#[serde(untagged)]
enum StringOrVec {
    One(String),
    Many(Vec<String>),
}

pub(crate) fn deserialize_category_tags<'de, D>(
    deserializer: D,
) -> Result<BTreeMap<String, Vec<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = BTreeMap::<String, StringOrVec>::deserialize(deserializer)?;
    Ok(raw
        .into_iter()
        .map(|(k, v)| {
            let tags = match v {
                StringOrVec::One(s) => vec![s],
                StringOrVec::Many(list) => list,
            };
            (k, tags)
        })
        .collect())
}

pub(crate) fn deserialize_opt_category_tags<'de, D>(
    deserializer: D,
) -> Result<Option<BTreeMap<String, Vec<String>>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = Option::<BTreeMap<String, StringOrVec>>::deserialize(deserializer)?;
    Ok(raw.map(|map| {
        map.into_iter()
            .map(|(k, v)| {
                let tags = match v {
                    StringOrVec::One(s) => vec![s],
                    StringOrVec::Many(list) => list,
                };
                (k, tags)
            })
            .collect()
    }))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(
        rename = "DryRun",
        alias = "dry-run",
        alias = "dry_run",
        alias = "dryRun"
    )]
    pub dry_run: bool,
    #[serde(rename = "Jsonify", alias = "jsonify")]
    pub jsonify: bool,
    #[serde(
        rename = "JsonArray",
        alias = "json-array",
        alias = "json_array",
        alias = "jsonArray",
        default
    )]
    pub json_array: bool,
    #[serde(
        rename = "Jobs",
        alias = "jobs",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub jobs: Option<usize>,
    #[serde(
        rename = "MetadataAliases",
        alias = "metadata-aliases",
        alias = "metadata_aliases",
        alias = "metadataAliases",
        default,
        deserialize_with = "deserialize_category_tags",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub metadata_aliases: BTreeMap<String, Vec<String>>,
    #[serde(
        rename = "IgnoreFile",
        alias = "ignore-file",
        alias = "ignore_file",
        alias = "ignoreFile"
    )]
    pub ignore_file: String,
    #[serde(
        rename = "RecipeSearchRoot",
        alias = "recipe-search-root",
        alias = "recipe_search_root",
        alias = "recipeSearchRoot"
    )]
    pub recipe_search_root: String,
    #[serde(
        rename = "LogLevel",
        alias = "log-level",
        alias = "log_level",
        alias = "logLevel"
    )]
    pub log_level: String,
    #[serde(
        rename = "TemplateFiles",
        alias = "template-files",
        alias = "template_files",
        alias = "templateFiles"
    )]
    pub template_files: Vec<String>,
    #[serde(
        rename = "WordWrap",
        alias = "word-wrap",
        alias = "word_wrap",
        alias = "wordWrap"
    )]
    pub word_wrap: usize,
    #[serde(
        rename = "OutputDir",
        alias = "output-dir",
        alias = "output_dir",
        alias = "outputDir"
    )]
    pub output_dir: String,
    #[serde(
        rename = "AssetsDir",
        alias = "assets-dir",
        alias = "assets_dir",
        alias = "assetsDir",
        default
    )]
    pub assets_dir: String,
    #[serde(
        rename = "ImageExt",
        alias = "image-ext",
        alias = "image_ext",
        alias = "imageExt",
        default
    )]
    pub image_ext: String,
    #[serde(
        rename = "ImageExtMap",
        alias = "image-ext-map",
        alias = "image_ext_map",
        alias = "imageExtMap",
        default,
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub image_ext_map: BTreeMap<String, String>,
    #[serde(
        rename = "ConvertImages",
        alias = "convert-images",
        alias = "convert_images",
        alias = "convertImages",
        default,
        skip_serializing_if = "String::is_empty"
    )]
    pub convert_images: String,
    #[serde(
        rename = "ImageQuality",
        alias = "image-quality",
        alias = "image_quality",
        alias = "imageQuality",
        default = "default_image_quality",
        skip_serializing_if = "is_default_image_quality"
    )]
    pub image_quality: u8,
    #[serde(
        rename = "OptimizePng",
        alias = "optimize-png",
        alias = "optimize_png",
        alias = "optimizePng",
        default
    )]
    pub optimize_png: bool,
    #[serde(
        rename = "OptimizePngLevel",
        alias = "optimize-png-level",
        alias = "optimize_png_level",
        alias = "optimizePngLevel",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub optimize_png_level: Option<u8>,
    #[serde(
        rename = "EmojiFile",
        alias = "emoji-file",
        alias = "emoji_file",
        alias = "emojiFile",
        default,
        skip_serializing_if = "String::is_empty"
    )]
    pub emoji_file: String,
    #[serde(
        rename = "Emoji",
        alias = "emoji",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub emoji: Option<serde_json::Value>,
    #[serde(
        rename = "WeightsFile",
        alias = "weights-file",
        alias = "weights_file",
        alias = "weightsFile",
        default,
        skip_serializing_if = "String::is_empty"
    )]
    pub weights_file: String,
    #[serde(
        rename = "LinkDirs",
        alias = "link-dirs",
        alias = "link_dirs",
        alias = "linkDirs",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    pub link_dirs: Vec<String>,
    #[serde(
        rename = "LinkInSteps",
        alias = "link-in-steps",
        alias = "link_in_steps",
        alias = "linkInSteps",
        default,
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub link_in_steps: bool,
    #[serde(
        rename = "IngredientAliases",
        alias = "ingredient-aliases",
        alias = "ingredient_aliases",
        alias = "ingredientAliases",
        default,
        deserialize_with = "deserialize_category_tags",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub ingredient_aliases: BTreeMap<String, Vec<String>>,
    #[serde(
        rename = "CanonicalAliasText",
        alias = "canonical-alias-text",
        alias = "canonical_alias_text",
        alias = "canonicalAliasText",
        default,
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub canonical_alias_text: bool,
    #[serde(
        rename = "CategoryTags",
        alias = "category-tags",
        alias = "category_tags",
        alias = "categoryTags",
        default,
        deserialize_with = "deserialize_category_tags",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub category_tags: BTreeMap<String, Vec<String>>,
    #[serde(
        rename = "RequiredMetadata",
        alias = "required-metadata",
        alias = "required_metadata",
        alias = "requiredMetadata",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    pub required_metadata: Vec<String>,
    #[serde(
        rename = "IgnoredIngredientsFile",
        alias = "ignored-ingredients-file",
        alias = "ignored_ingredients_file",
        alias = "ignoredIngredientsFile",
        default,
        skip_serializing_if = "String::is_empty"
    )]
    pub ignored_ingredients_file: String,
    #[serde(
        rename = "IgnoredIngredients",
        alias = "ignored-ingredients",
        alias = "ignored_ingredients",
        alias = "ignoredIngredients",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    pub ignored_ingredients: Vec<String>,
    #[serde(
        rename = "NavFile",
        alias = "nav-file",
        alias = "nav_file",
        alias = "navFile",
        default,
        skip_serializing_if = "String::is_empty"
    )]
    pub nav_file: String,
    #[serde(
        rename = "PruneNav",
        alias = "prune-nav",
        alias = "prune_nav",
        alias = "pruneNav",
        default
    )]
    pub prune_nav: bool,
    #[serde(
        rename = "NavIgnore",
        alias = "nav-ignore",
        alias = "nav_ignore",
        alias = "navIgnore",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    pub nav_ignore: Vec<String>,
    #[serde(
        rename = "Merge",
        alias = "merge",
        default,
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub merge: bool,
    #[serde(
        rename = "Force",
        alias = "force",
        default,
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub force: bool,
    #[serde(
        rename = "RecipeFiles",
        alias = "recipe-files",
        alias = "recipe_files",
        alias = "recipeFiles",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    pub recipe_files: Vec<String>,
    #[serde(
        rename = "NoteStyle",
        alias = "note-style",
        alias = "note_style",
        alias = "noteStyle",
        default = "default_note_style"
    )]
    pub note_style: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            dry_run: false,
            jsonify: false,
            json_array: false,
            jobs: None,
            metadata_aliases: BTreeMap::new(),
            ignore_file: ".cookdocsignore".to_string(),
            recipe_search_root: ".".to_string(),
            log_level: "info".to_string(),
            template_files: vec!["recipe.md.gotmpl".to_string()],
            word_wrap: 120,
            output_dir: String::new(),
            assets_dir: String::new(),
            image_ext: String::new(),
            image_ext_map: BTreeMap::new(),
            convert_images: String::new(),
            image_quality: DEFAULT_IMAGE_QUALITY,
            optimize_png: false,
            optimize_png_level: None,
            emoji_file: String::new(),
            emoji: None,
            weights_file: String::new(),
            link_dirs: Vec::new(),
            link_in_steps: false,
            ingredient_aliases: BTreeMap::new(),
            canonical_alias_text: false,
            category_tags: BTreeMap::new(),
            required_metadata: Vec::new(),
            ignored_ingredients_file: String::new(),
            ignored_ingredients: Vec::new(),
            nav_file: String::new(),
            prune_nav: false,
            nav_ignore: Vec::new(),
            merge: false,
            force: false,
            recipe_files: Vec::new(),
            note_style: default_note_style(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngredientAmount {
    #[serde(rename = "IsNumeric")]
    pub is_numeric: bool,
    #[serde(rename = "Quantity")]
    pub quantity: f64,
    #[serde(rename = "QuantityRaw")]
    pub quantity_raw: String,
    #[serde(rename = "Unit")]
    pub unit: String,
    #[serde(rename = "Fixed", default, skip_serializing_if = "std::ops::Not::not")]
    pub fixed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ingredient {
    #[serde(rename = "Name")]
    pub name: String,
    #[serde(rename = "Amount")]
    pub amount: IngredientAmount,
    #[serde(rename = "Note", default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(
        rename = "Optional",
        default,
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub optional: bool,
    #[serde(
        rename = "Reference",
        default,
        skip_serializing_if = "String::is_empty"
    )]
    pub reference: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cookware {
    #[serde(rename = "IsNumeric")]
    pub is_numeric: bool,
    #[serde(rename = "Name")]
    pub name: String,
    #[serde(rename = "Quantity")]
    pub quantity: f64,
    #[serde(rename = "QuantityRaw")]
    pub quantity_raw: String,
    #[serde(rename = "Note", default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(
        rename = "Optional",
        default,
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub optional: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Timer {
    #[serde(rename = "Name")]
    pub name: String,
    #[serde(rename = "Duration")]
    pub duration: f64,
    #[serde(
        rename = "DurationRaw",
        default,
        skip_serializing_if = "String::is_empty"
    )]
    pub duration_raw: String,
    #[serde(rename = "Unit")]
    pub unit: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Step {
    #[serde(rename = "Directions")]
    pub directions: String,
    #[serde(rename = "Timers")]
    pub timers: Vec<Timer>,
    #[serde(rename = "Ingredients")]
    pub ingredients: Vec<Ingredient>,
    #[serde(rename = "Cookware")]
    pub cookware: Vec<Cookware>,
    #[serde(rename = "Comments")]
    pub comments: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Info {
    #[serde(rename = "ImageFileName")]
    pub image_file_name: String,
    #[serde(rename = "ImageFilePath")]
    pub image_file_path: String,
    #[serde(rename = "ImageSlug", default)]
    pub image_slug: String,
    /// First image URL from the `image`, `images`, `picture` or `pictures` metadata, when no companion file exists.
    #[serde(rename = "ImageURL", default)]
    pub image_url: String,
    #[serde(rename = "NewRecipeFilePath")]
    pub new_recipe_file_path: String,
    #[serde(rename = "RecipeName")]
    pub recipe_name: String,
    #[serde(rename = "RecipeSlug", default)]
    pub recipe_slug: String,
    #[serde(rename = "RecipeFilePath")]
    pub recipe_file_path: String,
    #[serde(rename = "RelRoot", default)]
    pub rel_root: String,
    #[serde(rename = "Categories", default)]
    pub categories: Vec<String>,
    #[serde(rename = "DefaultTags", default)]
    pub default_tags: Vec<String>,
    #[serde(rename = "Tags", default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SectionItem {
    #[serde(rename = "Kind")]
    pub kind: String,
    #[serde(rename = "StepNumber", default, skip_serializing_if = "is_zero_usize")]
    pub step_number: usize,
    #[serde(rename = "Step", default, skip_serializing_if = "Option::is_none")]
    pub step: Option<Step>,
    #[serde(rename = "Note", default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Section {
    #[serde(rename = "Name")]
    pub name: String,
    #[serde(rename = "Steps")]
    pub steps: Vec<Step>,
    #[serde(rename = "Notes", default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    #[serde(rename = "Items", default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<SectionItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recipe {
    #[serde(rename = "Steps")]
    pub steps: Vec<Step>,
    #[serde(rename = "Sections", default, skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<Section>,
    #[serde(rename = "Notes", default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    #[serde(rename = "Ingredients", default)]
    pub ingredients: Vec<Ingredient>,
    #[serde(rename = "Cookware", default)]
    pub cookware: Vec<Cookware>,
    #[serde(rename = "Metadata")]
    pub metadata: HashMap<String, String>,
    #[serde(rename = "Frontmatter", default)]
    pub frontmatter: BTreeMap<String, serde_json::Value>,
    #[serde(rename = "Config")]
    pub config: Config,
    #[serde(rename = "Info")]
    pub info: Info,
}
