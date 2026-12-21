//! Backend preference and ordered retry policy. Kept free of GPU resources so
//! fallback behavior can be tested without a display server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Attempt {
    pub(super) backends: wgpu::Backends,
    pub(super) reject_software: bool,
}

pub(super) fn attempts(requested: Option<wgpu::Backends>, reject_software: bool) -> Vec<Attempt> {
    if let Some(backends) = requested {
        // Honor wgpu's diagnostic override, rather than silently trying a
        // different backend when the explicitly requested one is unavailable.
        return vec![Attempt {
            backends,
            reject_software,
        }];
    }
    vec![
        Attempt {
            backends: wgpu::Backends::VULKAN,
            reject_software: true,
        },
        Attempt {
            backends: wgpu::Backends::VULKAN | wgpu::Backends::GL,
            reject_software,
        },
    ]
}

pub(super) fn initialize<T>(
    attempts: &[Attempt],
    mut try_create: impl FnMut(Attempt) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let mut errors = Vec::new();
    for &attempt in attempts {
        match try_create(attempt) {
            Ok(value) => return Ok(value),
            Err(error) => {
                log::info!(
                    "Graphics initialization with {:?} failed: {error:#}",
                    attempt.backends
                );
                errors.push(format!("{:?}: {error:#}", attempt.backends));
            }
        }
    }
    anyhow::bail!("No usable graphics backend: {}", errors.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_defers_gl_and_preserves_software_fallback() {
        let plan = attempts(None, false);
        assert_eq!(
            plan[0],
            Attempt {
                backends: wgpu::Backends::VULKAN,
                reject_software: true
            }
        );
        assert_eq!(
            plan[1],
            Attempt {
                backends: wgpu::Backends::VULKAN | wgpu::Backends::GL,
                reject_software: false
            }
        );
    }

    #[test]
    fn recovery_never_selects_software() {
        assert!(
            attempts(None, true)
                .iter()
                .all(|attempt| attempt.reject_software)
        );
    }

    #[test]
    fn explicit_backend_does_not_fall_back() {
        for reject_software in [false, true] {
            assert_eq!(
                attempts(Some(wgpu::Backends::GL), reject_software),
                vec![Attempt {
                    backends: wgpu::Backends::GL,
                    reject_software
                }]
            );
        }
    }

    #[test]
    fn success_does_not_initialize_fallback() {
        let mut calls = 0;
        let value = initialize(&attempts(None, false), |_| {
            calls += 1;
            Ok(42)
        })
        .unwrap();
        assert_eq!((value, calls), (42, 1));
    }

    #[test]
    fn failure_tries_compatibility_backend() {
        let mut calls = 0;
        let result = initialize(&attempts(None, false), |attempt| {
            calls += 1;
            if attempt.backends == wgpu::Backends::VULKAN {
                anyhow::bail!("no hardware Vulkan");
            }
            Ok(42)
        });
        assert_eq!((result.unwrap(), calls), (42, 2));
    }

    #[test]
    fn total_failure_reports_both_attempts() {
        let error = initialize::<()>(&attempts(None, false), |attempt| {
            anyhow::bail!("unavailable {:?}", attempt.backends)
        })
        .unwrap_err()
        .to_string();
        assert!(error.contains("VULKAN"));
        assert!(error.contains("GL"));
        assert_eq!(error.matches("unavailable").count(), 2);
    }
}
