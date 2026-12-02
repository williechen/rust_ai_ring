use serde::Deserialize;
use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProfileError {
    #[error("名字不可空白")]
    EmptyName,
    #[error("種類不可空白")]
    EmptySpecies,
    #[error("喜好、個性、興趣不可包含空白項目")]
    EmptyTag,
    #[error("外觀覆寫不可為空白")]
    EmptyOverride,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppearanceOverride {
    #[serde(rename = "顏色", default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(rename = "風格", default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PetProfile {
    #[serde(rename = "名字")]
    pub name: String,
    #[serde(rename = "種類")]
    pub species: String,
    #[serde(rename = "喜好")]
    pub likes: Vec<String>,
    #[serde(rename = "個性")]
    pub personality: Vec<String>,
    #[serde(rename = "興趣")]
    pub interests: Vec<String>,
    #[serde(rename = "外觀", default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<AppearanceOverride>,
}

impl PetProfile {
    pub fn validate(&self) -> Result<(), ProfileError> {
        if self.name.trim().is_empty() {
            return Err(ProfileError::EmptyName);
        }
        if self.species.trim().is_empty() {
            return Err(ProfileError::EmptySpecies);
        }
        if self
            .likes
            .iter()
            .chain(self.personality.iter())
            .chain(self.interests.iter())
            .any(|s| s.trim().is_empty())
        {
            return Err(ProfileError::EmptyTag);
        }
        if let Some(a) = &self.appearance
            && (a.color.as_deref().is_some_and(|s| s.trim().is_empty())
                || a.style.as_deref().is_some_and(|s| s.trim().is_empty()))
        {
            return Err(ProfileError::EmptyOverride);
        }

        Ok(())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ProfileCodecError {
    #[error("invalid profile: {0}")]
    Invalid(#[from] ProfileError),
    #[error("json codec error: {0}")]
    Json(#[from] serde_json::Error),
}

pub fn decode_profile(input: &str) -> Result<PetProfile, ProfileCodecError> {
    let profile: PetProfile = serde_json::from_str(input)?;
    profile.validate()?;
    Ok(profile)
}

pub fn encode_profile(profile: &PetProfile) -> Result<String, ProfileCodecError> {
    profile.validate()?;
    Ok(serde_json::to_string_pretty(profile)?)
}

pub fn resolve_appearance(
    defaults: &AppearanceOverride,
    user: Option<&AppearanceOverride>,
) -> AppearanceOverride {
    AppearanceOverride {
        color: user
            .and_then(|v| v.color.clone())
            .or_else(|| defaults.color.clone()),
        style: user
            .and_then(|v| v.style.clone())
            .or_else(|| defaults.style.clone()),
    }
}

/// 先驗證使用者設定，再依使用者覆寫優先規則解析外觀。
pub fn resolve_validated_appearance(
    profile: &PetProfile,
    defaults: &AppearanceOverride,
) -> Result<AppearanceOverride, ProfileError> {
    profile.validate()?;
    Ok(resolve_appearance(defaults, profile.appearance.as_ref()))
}

#[cfg(test)]
mod appearance_resolution_tests {
    use crate::pcm::pcm2001::api_service::profile::*;

    #[test]
    fn user_color_wins_and_style_falls_back() {
        let defaults = AppearanceOverride {
            color: Some("藍".into()),
            style: Some("像素".into()),
        };
        let user = AppearanceOverride {
            color: Some("紅".into()),
            style: None,
        };
        let result = resolve_appearance(&defaults, Some(&user));
        assert_eq!(result.color.as_deref(), Some("紅"));
        assert_eq!(result.style.as_deref(), Some("像素"));
    }
    #[test]
    fn absent_override_keeps_defaults() {
        let defaults = AppearanceOverride {
            color: Some("藍".into()),
            style: None,
        };
        assert_eq!(resolve_appearance(&defaults, None), defaults);
    }
    #[test]
    fn no_defaults_stays_empty() {
        let defaults = AppearanceOverride::default();
        assert_eq!(resolve_appearance(&defaults, None), defaults);
    }
}

#[cfg(test)]
mod validated_appearance_tests {
    use crate::pcm::pcm2001::api_service::profile::*;

    fn profile(appearance: Option<AppearanceOverride>) -> PetProfile {
        PetProfile {
            name: "小白".into(),
            species: "貓".into(),
            likes: vec!["玩耍".into()],
            personality: vec!["活潑".into()],
            interests: vec!["探索".into()],
            appearance,
        }
    }

    #[test]
    fn invalid_override_never_returns_resolved_appearance() {
        let pet = profile(Some(AppearanceOverride {
            color: Some("   ".into()),
            style: None,
        }));
        let defaults = AppearanceOverride {
            color: Some("藍".into()),
            style: Some("像素".into()),
        };
        assert_eq!(
            resolve_validated_appearance(&pet, &defaults),
            Err(ProfileError::EmptyOverride)
        );
    }

    #[test]
    fn valid_override_inherits_unspecified_fields() {
        let pet = profile(Some(AppearanceOverride {
            color: Some("紅".into()),
            style: None,
        }));
        let defaults = AppearanceOverride {
            color: Some("藍".into()),
            style: Some("像素".into()),
        };
        let actual = resolve_validated_appearance(&pet, &defaults).unwrap();
        assert_eq!(actual.color.as_deref(), Some("紅"));
        assert_eq!(actual.style.as_deref(), Some("像素"));
    }

    #[test]
    fn no_override_uses_defaults() {
        let pet = profile(None);
        let defaults = AppearanceOverride {
            color: Some("藍".into()),
            style: None,
        };
        assert_eq!(resolve_validated_appearance(&pet, &defaults), Ok(defaults));
    }
}
