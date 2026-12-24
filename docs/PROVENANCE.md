# Code provenance

This repository is an independently authored implementation using public Tauri and Win32 APIs. Hunia UI's architecture and CI workflow conventions informed the design; no Hunia UI/Seelen UI source, styles, installers, images or keys were reused. ExtendScreen was treated only as a functional reference. The logo is a new geometric placeholder.

The repository does not declare a distribution license for original code yet; the owner should choose one before external redistribution. Dependency licenses are maintained by their respective projects and must be reviewed before distribution. No claim is made that the project shares Hunia UI's AGPL license or that third-party dependencies are owned by Hunia.


- Window capture pilot dependencies: windows-capture 1.5.0 (MIT, [upstream release source](https://github.com/NiiightmareXD/windows-capture/tree/94d0c904dcd22f01c2105f01e5d56ff2e578bc71)), jpeg-encoder 0.6.1 ((MIT OR Apache-2.0) AND IJG, [registry](https://crates.io/crates/jpeg-encoder/0.6.1)). Used as Cargo dependencies, not copied source. Include their license notices when distributing binaries. No Hunia UI or ExtendScreen code was reused.
