//! Tests of core behaviour that need higher layers (scanner, tools, hardware). They moved here
//! from `crates/winblast-core` when core became its own crate (2.0 M1).

use winblast0::core::i18n::Language;
use winblast0::core::risk::*;
use winblast0::core::tweak_i18n::*;

use winblast0::scanner::telemetry_scanner::KNOWN_TELEMETRY_SERVICES;
use winblast0::tools::features_apps::{curated_windows_features_meta, CURATED_WINGET_APPS};

const NON_ENGLISH_LANGS: [Language; 7] = [
    Language::Turkish,
    Language::German,
    Language::French,
    Language::Spanish,
    Language::Russian,
    Language::Chinese,
    Language::Japanese,
];

#[test]
fn test_winget_optional_features_and_telemetry_services() {
    assert_eq!(CURATED_WINGET_APPS.len(), 12);
    for app in CURATED_WINGET_APPS {
        assert!(localize_winget(Language::English, app.id).is_none());
        for lang in NON_ENGLISH_LANGS {
            let (cat, desc) = localize_winget(lang, app.id).unwrap_or_else(|| {
                panic!("Missing WinGet localization for '{}' in {:?}", app.id, lang)
            });
            assert!(!cat.trim().is_empty());
            assert!(!desc.trim().is_empty());
        }
    }

    let feats = curated_windows_features_meta();
    assert_eq!(feats.len(), 10);
    for (name, _, _, _, _) in &feats {
        assert!(localize_optional_feature(Language::English, name).is_none());
        for lang in NON_ENGLISH_LANGS {
            let (disp, desc) = localize_optional_feature(lang, name).unwrap_or_else(|| {
                panic!("Missing feature localization for '{}' in {:?}", name, lang)
            });
            assert!(!disp.trim().is_empty());
            assert!(!desc.trim().is_empty());
        }
    }
    // Prefix matching when DISM version suffix differs or is omitted
    assert!(localize_optional_feature(
        Language::Russian,
        "Browser.InternetExplorer~~~~0.0.99.0"
    )
    .is_some());
    assert!(localize_optional_feature(Language::Japanese, "App.StepsRecorder").is_some());

    assert_eq!(KNOWN_TELEMETRY_SERVICES.len(), 9);
    for (svc, _) in KNOWN_TELEMETRY_SERVICES {
        assert!(localize_telemetry_service(Language::English, svc).is_none());
        for lang in NON_ENGLISH_LANGS {
            let text = localize_telemetry_service(lang, svc).unwrap_or_else(|| {
                panic!(
                    "Missing telemetry service localization for '{}' in {:?}",
                    svc, lang
                )
            });
            assert!(!text.trim().is_empty());
        }
    }
    for lang in NON_ENGLISH_LANGS {
        assert!(localize_telemetry_service(lang, "Razer Synapse Service").is_some());
    }
}

#[test]
fn test_gpu_vendor_compatibility() {
    use winblast0::hardware::gpu::{detect_vendor, set_gpu_msi_mode, GpuVendor};

    // 1. PCI Hardware Vendor ID detection
    assert_eq!(
        detect_vendor(
            "PCI\\VEN_10DE&DEV_2684&SUBSYS_16E810DE",
            "3D Video Controller"
        ),
        GpuVendor::Nvidia
    );
    assert_eq!(
        detect_vendor("PCI\\VEN_1002&DEV_73DF&SUBSYS_0C011002", "Display"),
        GpuVendor::Amd
    );
    assert_eq!(
        detect_vendor("PCI\\VEN_1022&DEV_1638", "Display Controller"),
        GpuVendor::Amd
    );
    assert_eq!(
        detect_vendor("PCI\\VEN_8086&DEV_56A0&SUBSYS_00008086", "Video Controller"),
        GpuVendor::Intel
    );

    // 2. Driver name fallbacks
    assert_eq!(
        detect_vendor("", "NVIDIA GeForce RTX 4090"),
        GpuVendor::Nvidia
    );
    assert_eq!(detect_vendor("", "AMD Radeon RX 7900 XTX"), GpuVendor::Amd);
    assert_eq!(
        detect_vendor("", "Intel(R) Arc(TM) A770 Graphics"),
        GpuVendor::Intel
    );
    assert_eq!(
        detect_vendor("", "Intel(R) UHD Graphics 770"),
        GpuVendor::Intel
    );

    // 3. Virtual display adapters & unexpected/empty PnP IDs (must not panic)
    assert_eq!(
        detect_vendor(
            "ROOT\\BASICDISPLAY\\0000",
            "Microsoft Basic Display Adapter"
        ),
        GpuVendor::Unknown
    );
    assert_eq!(
        detect_vendor("PCI\\VEN_15AD&DEV_0405", "VMware SVGA 3D"),
        GpuVendor::Unknown
    );
    assert_eq!(
        detect_vendor("PCI\\VEN_80EE&DEV_BEEF", "VirtualBox Graphics Adapter"),
        GpuVendor::Unknown
    );
    assert_eq!(detect_vendor("", ""), GpuVendor::Unknown);
    assert_eq!(
        detect_vendor("UNKNOWN_ID", "Unknown GPU"),
        GpuVendor::Unknown
    );

    // 4. MSI mode error handling on empty or whitespace PnP ID
    assert!(set_gpu_msi_mode("", true, 2).is_err());
    assert!(set_gpu_msi_mode("   ", false, 3).is_err());

    // 5. GpuVendor string representation
    assert_eq!(GpuVendor::Nvidia.as_str(), "NVIDIA");
    assert_eq!(GpuVendor::Amd.as_str(), "AMD");
    assert_eq!(GpuVendor::Intel.as_str(), "Intel");
    assert_eq!(GpuVendor::Unknown.as_str(), "Unknown");

    // 6. Vendor compatibility matrix
    let mut tweak = TweakDefinition {
        id: "nvidia_test".into(),
        title: "NVIDIA Test".into(),
        category: "GPU Tuning".into(),
        description: "Test".into(),
        easy_mode_included: false,
        os_req: OsRequirement {
            min_build: 19041,
            max_build: None,
            editions: vec![],
        },
        valuation: RiskValuation {
            stability_risk: RiskLevel::Safe,
            performance_gain: 3,
            privacy_gain: 0,
            reversibility: Reversibility::Instant,
            broken_features: vec![],
            security: Default::default(),
        },
        actions: vec![],
        gpu_vendor: Some("NVIDIA".into()),
        sub_category: None,
        unattend_safe: false,
        source_attribution: None,
        fallbacks: Vec::new(),
        prerequisites: Vec::new(),
        conflicts_with: Vec::new(),
    };

    // System with NVIDIA GPU
    let nvidia_sys = [GpuVendor::Nvidia];
    assert!(tweak.is_gpu_vendor_compatible(&nvidia_sys));

    // System with AMD GPU
    let amd_sys = [GpuVendor::Amd];
    assert!(!tweak.is_gpu_vendor_compatible(&amd_sys));

    // System with Intel GPU
    let intel_sys = [GpuVendor::Intel];
    assert!(!tweak.is_gpu_vendor_compatible(&intel_sys));

    // Multi-GPU system (Discrete NVIDIA + Integrated Intel)
    let dual_sys = [GpuVendor::Intel, GpuVendor::Nvidia];
    assert!(tweak.is_gpu_vendor_compatible(&dual_sys));

    // Tweak requiring AMD
    tweak.gpu_vendor = Some("AMD".into());
    assert!(!tweak.is_gpu_vendor_compatible(&nvidia_sys));
    assert!(tweak.is_gpu_vendor_compatible(&amd_sys));
    assert!(!tweak.is_gpu_vendor_compatible(&dual_sys));

    // Tweak requiring Intel
    tweak.gpu_vendor = Some("Intel".into());
    assert!(!tweak.is_gpu_vendor_compatible(&nvidia_sys));
    assert!(tweak.is_gpu_vendor_compatible(&intel_sys));
    assert!(tweak.is_gpu_vendor_compatible(&dual_sys));

    // Neutral tweak
    tweak.gpu_vendor = None;
    assert!(tweak.is_gpu_vendor_compatible(&nvidia_sys));
    assert!(tweak.is_gpu_vendor_compatible(&amd_sys));
    assert!(tweak.is_gpu_vendor_compatible(&dual_sys));
    assert!(tweak.is_gpu_vendor_compatible(&[]));
}
