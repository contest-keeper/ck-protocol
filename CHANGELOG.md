# Changelog

## [0.14.0](https://github.com/contest-keeper/ck-protocol/compare/v0.13.0...v0.14.0) (2026-12-25)


### Features

* make the computer name pattern optional ([#127](https://github.com/contest-keeper/ck-protocol/issues/127)) ([5edce5e](https://github.com/contest-keeper/ck-protocol/commit/5edce5ed2d2bf2d785b20ccf601c1685c3d44f45))

## [0.13.0](https://github.com/contest-keeper/ck-protocol/compare/v0.12.0...v0.13.0) (2026-12-20)


### Features

* add an optional battery field to the heartbeat ([#118](https://github.com/contest-keeper/ck-protocol/issues/118)) ([5a4c50e](https://github.com/contest-keeper/ck-protocol/commit/5a4c50ecff59ce83abb33d7f2c8dae8b0545cf84))
* add an optional picture time to the network alert ([#121](https://github.com/contest-keeper/ck-protocol/issues/121)) ([df04d48](https://github.com/contest-keeper/ck-protocol/commit/df04d48ea5462c107427a5ffc1a79fd72c6c8e95))
* add optional boot and internal flags to a reported device ([#120](https://github.com/contest-keeper/ck-protocol/issues/120)) ([edaea98](https://github.com/contest-keeper/ck-protocol/commit/edaea98c491ee31a8365d35582c8bbd769cd3341))

## [0.12.0](https://github.com/contest-keeper/ck-protocol/compare/v0.11.0...v0.12.0) (2026-12-14)


### Features

* accept offline docs bookmarks and a language setting ([#115](https://github.com/contest-keeper/ck-protocol/issues/115)) ([2a5d463](https://github.com/contest-keeper/ck-protocol/commit/2a5d46356534a0fc3d0a9e92bf9e5bfb9a59f0c7))

## [0.11.0](https://github.com/contest-keeper/ck-protocol/compare/v0.10.0...v0.11.0) (2026-12-10)


### Features

* add device inventory protocol ([#103](https://github.com/contest-keeper/ck-protocol/issues/103)) ([777fff5](https://github.com/contest-keeper/ck-protocol/commit/777fff5abe7dfe4ef6ac717069484f319849c90c))
* add notice_language to the stick settings ([#108](https://github.com/contest-keeper/ck-protocol/issues/108)) ([116cdda](https://github.com/contest-keeper/ck-protocol/commit/116cddac95ad05ff45d553666905422bbab13d96))
* add the devices event size bound ([#106](https://github.com/contest-keeper/ck-protocol/issues/106)) ([22c1adb](https://github.com/contest-keeper/ck-protocol/commit/22c1adbac076b72aa9de7a2ed9aa95b12383b92c))
* add the duplicate event message to the protocol crate ([#110](https://github.com/contest-keeper/ck-protocol/issues/110)) ([0d22159](https://github.com/contest-keeper/ck-protocol/commit/0d2215922bbc0d8737cefba0ffde463188616070))


### Bug Fixes

* hide the boot nonce from SessionReply debug output ([#109](https://github.com/contest-keeper/ck-protocol/issues/109)) ([fe1042f](https://github.com/contest-keeper/ck-protocol/commit/fe1042f40be6b36dc5983147e9bf8a5a0961f55f))
* update the yanked serde resolution ([#104](https://github.com/contest-keeper/ck-protocol/issues/104)) ([12fcdb8](https://github.com/contest-keeper/ck-protocol/commit/12fcdb8658ce50efea4e73d869df2a0e98a34cf6))

## [0.10.0](https://github.com/contest-keeper/ck-protocol/compare/v0.9.0...v0.10.0) (2026-12-08)


### Features

* add contest window, encryption, pins, fallback, privacy and docs settings ([#101](https://github.com/contest-keeper/ck-protocol/issues/101)) ([848e13c](https://github.com/contest-keeper/ck-protocol/commit/848e13c404479572a6fe7e4406359ed220033e02))
* add resend, self-test, pause, window and note actions and their events ([#100](https://github.com/contest-keeper/ck-protocol/issues/100)) ([01c2092](https://github.com/contest-keeper/ck-protocol/commit/01c209279c53dc1a5bc5fa6bf5f1b80144169c1b))
* add session rotation types, boot keys and tagged signing ([#102](https://github.com/contest-keeper/ck-protocol/issues/102)) ([62fa71e](https://github.com/contest-keeper/ck-protocol/commit/62fa71e3bc0cb388c9036aa6b88dcda27aedc826))
* report capabilities, queue, protection and clock in the heartbeat ([#99](https://github.com/contest-keeper/ck-protocol/issues/99)) ([14f703d](https://github.com/contest-keeper/ck-protocol/commit/14f703d957332d95047aef17c171b79c662be38c))
* report networks and bluetooth devices in the heartbeat ([#97](https://github.com/contest-keeper/ck-protocol/issues/97)) ([7f61696](https://github.com/contest-keeper/ck-protocol/commit/7f61696ce813a4643b2da92c837ef223c0fdb5db))

## [0.9.0](https://github.com/contest-keeper/ck-protocol/compare/v0.8.0...v0.9.0) (2026-12-06)


### Features

* add a domain-tagged signature to signed commands ([#91](https://github.com/contest-keeper/ck-protocol/issues/91)) ([a0232c4](https://github.com/contest-keeper/ck-protocol/commit/a0232c4cedc13c51be7a1b2735577b8a315f4109))
* add identity_required setting, network alert and account events ([#82](https://github.com/contest-keeper/ck-protocol/issues/82)) ([9638b76](https://github.com/contest-keeper/ck-protocol/commit/9638b7655977d2648e5b24025b501a553544849b))
* add replace and reset commands for the whole allowlist ([#84](https://github.com/contest-keeper/ck-protocol/issues/84)) ([bdf5fc5](https://github.com/contest-keeper/ck-protocol/commit/bdf5fc5aa11a0a674189734aa54bbc0e94f21141))
* add wifi security and hidden fields ([#85](https://github.com/contest-keeper/ck-protocol/issues/85)) ([3dcd9ed](https://github.com/contest-keeper/ck-protocol/commit/3dcd9ed90ca28c21f6779f26a5090db0f646f686))
* let the heartbeat report where the event chain ends ([#92](https://github.com/contest-keeper/ck-protocol/issues/92)) ([6892051](https://github.com/contest-keeper/ck-protocol/commit/68920513adcb8148a23701ff9b4034169e893c49))
* report a missing settings file in the config trust ([#89](https://github.com/contest-keeper/ck-protocol/issues/89)) ([1ccb123](https://github.com/contest-keeper/ck-protocol/commit/1ccb123f0c4b1a1254059b909bac6dfb20f270ce))


### Bug Fixes

* cap fat file reads in ck-image ([#96](https://github.com/contest-keeper/ck-protocol/issues/96)) ([60c09e6](https://github.com/contest-keeper/ck-protocol/commit/60c09e6058e8d6bbd606552d6f9a7abf1db1f00b))
* do not panic in the command check near the end of the calendar ([#94](https://github.com/contest-keeper/ck-protocol/issues/94)) ([84fb9fd](https://github.com/contest-keeper/ck-protocol/commit/84fb9fd2eb65ae8e31963f8cd29e34097a77897d))
* refuse text direction overrides in messages and names ([#90](https://github.com/contest-keeper/ck-protocol/issues/90)) ([1f729b9](https://github.com/contest-keeper/ck-protocol/commit/1f729b96a8e54b9db59e763bc846022eb19e180c))
* use the public suffix list to refuse shared suffixes in allowed sites ([#88](https://github.com/contest-keeper/ck-protocol/issues/88)) ([3c3e191](https://github.com/contest-keeper/ck-protocol/commit/3c3e19112dbb30e012f2db534c6a3342f4d4c647))

## [0.8.0](https://github.com/contest-keeper/ck-protocol/compare/v0.7.2...v0.8.0) (2026-12-04)


### Features

* add a list of files for the contestant's desktop to the settings ([1786b85](https://github.com/contest-keeper/ck-protocol/commit/1786b85a2850acf193438423adf1addc1a9e1a85))
* add start and stop recording actions ([#72](https://github.com/contest-keeper/ck-protocol/issues/72)) ([4456a15](https://github.com/contest-keeper/ck-protocol/commit/4456a15f3401bb8bcd1efd2377eedd024f322a38))
* add the screenshot command and the message and team events ([#70](https://github.com/contest-keeper/ck-protocol/issues/70)) ([aa9083f](https://github.com/contest-keeper/ck-protocol/commit/aa9083ff07ee3ffd3728f7db797e2b3092881ba8))
* add the set_allowed_sites command ([19f11b3](https://github.com/contest-keeper/ck-protocol/commit/19f11b3cfa91e9ac012baf05aef1865dd0b37a4c))


### Bug Fixes

* refuse a timestamp whose utc year cannot be held instead of panicking ([#78](https://github.com/contest-keeper/ck-protocol/issues/78)) ([06f1eed](https://github.com/contest-keeper/ck-protocol/commit/06f1eedc894b629c958ce8289bddfaffef25825c))
* stop verify_chain overflowing at the last sequence number ([#79](https://github.com/contest-keeper/ck-protocol/issues/79)) ([08f6f2e](https://github.com/contest-keeper/ck-protocol/commit/08f6f2eac93dc4797773713242e618d20feaae97))

## [0.7.2](https://github.com/contest-keeper/ck-protocol/compare/v0.7.1...v0.7.2) (2026-12-02)


### Bug Fixes

* resolve sonarcloud findings ([#66](https://github.com/contest-keeper/ck-protocol/issues/66)) ([a00f27f](https://github.com/contest-keeper/ck-protocol/commit/a00f27fc88479890a6979badbfcf60df544359de))

## [0.7.1](https://github.com/contest-keeper/ck-protocol/compare/v0.7.0...v0.7.1) (2026-11-30)


### Bug Fixes

* move ck-crypto to ed25519-dalek 3 for the patched curve25519-dalek ([#59](https://github.com/contest-keeper/ck-protocol/issues/59)) ([25c803a](https://github.com/contest-keeper/ck-protocol/commit/25c803ace756342cde38aed56f56c80f1b5d0c6a))

## [0.7.0](https://github.com/contest-keeper/ck-protocol/compare/v0.6.1...v0.7.0) (2026-11-29)


### Features

* add the allow_other_wifi setting ([#57](https://github.com/contest-keeper/ck-protocol/issues/57)) ([e395823](https://github.com/contest-keeper/ck-protocol/commit/e3958239d7d61e18fefaa08f5ef15432144b9095))

## [0.6.1](https://github.com/contest-keeper/ck-protocol/compare/v0.6.0...v0.6.1) (2026-11-26)


### Bug Fixes

* harden settings checks and the efi dot entry repair ([#54](https://github.com/contest-keeper/ck-protocol/issues/54)) ([2100b30](https://github.com/contest-keeper/ck-protocol/commit/2100b309a5e4a637039d8b79f70e8a25992c4f9c))

## [0.6.0](https://github.com/contest-keeper/ck-protocol/compare/v0.5.1...v0.6.0) (2026-11-24)


### Features

* add the block_usb_storage setting ([#52](https://github.com/contest-keeper/ck-protocol/issues/52)) ([9af064a](https://github.com/contest-keeper/ck-protocol/commit/9af064ac5e9b1d1fd788485a329c98ac46c1f98a))

## [0.5.1](https://github.com/contest-keeper/ck-protocol/compare/v0.5.0...v0.5.1) (2026-11-24)


### Bug Fixes

* refuse wallpaper names with a colon or control characters ([#49](https://github.com/contest-keeper/ck-protocol/issues/49)) ([02e1813](https://github.com/contest-keeper/ck-protocol/commit/02e18132f7700eedd9ee9681c032b8fc72d1a71e))

## [0.5.0](https://github.com/contest-keeper/ck-protocol/compare/v0.4.0...v0.5.0) (2026-11-20)


### Features

* add signed stick settings ([#40](https://github.com/contest-keeper/ck-protocol/issues/40)) ([f4796fe](https://github.com/contest-keeper/ck-protocol/commit/f4796fe7f0546076f1013fb842f85af30dbfb05d))

## [0.4.0](https://github.com/contest-keeper/ck-protocol/compare/v0.3.0...v0.4.0) (2026-11-19)


### Features

* add the first boot enrolment config ([293131b](https://github.com/contest-keeper/ck-protocol/commit/293131bab0de9c55d508d04f446b3803420f1ec0))
* add the signed screen unlock action ([e2c72b0](https://github.com/contest-keeper/ck-protocol/commit/e2c72b0378696447049a0dbe9df29e87bca2b46d))

## [0.3.0](https://github.com/contest-keeper/ck-protocol/compare/v0.2.0...v0.3.0) (2026-11-19)


### Features

* read and write files on the ckconfig partition in ck-image ([#35](https://github.com/contest-keeper/ck-protocol/issues/35)) ([407dc1c](https://github.com/contest-keeper/ck-protocol/commit/407dc1c61070b5c37c6c32b3e3decc317e7e31d4))

## [0.2.0](https://github.com/contest-keeper/ck-protocol/compare/v0.1.0...v0.2.0) (2026-11-18)


### Features

* add GPT reading, in-place EFI file access and image copying ([#7](https://github.com/contest-keeper/ck-protocol/issues/7)) ([9bca200](https://github.com/contest-keeper/ck-protocol/commit/9bca2004f31e81331fb567678d8369bbe6831687))
* add hub commands, signed envelope and ack event ([#24](https://github.com/contest-keeper/ck-protocol/issues/24)) ([616e4e1](https://github.com/contest-keeper/ck-protocol/commit/616e4e147afc7e77673b885cf35b861d8b5171f5))
* add settings, stick config and heartbeat types ([#5](https://github.com/contest-keeper/ck-protocol/issues/5)) ([eba2311](https://github.com/contest-keeper/ck-protocol/commit/eba2311c553f218f7dd44ab650ee4d218925ce36))
* add stick token generation and HMAC signing ([#6](https://github.com/contest-keeper/ck-protocol/issues/6)) ([97e0627](https://github.com/contest-keeper/ck-protocol/commit/97e0627323a3ce758a80bf28c090798feccda1da))
* add the admin password hash setting ([#25](https://github.com/contest-keeper/ck-protocol/issues/25)) ([5b46dc5](https://github.com/contest-keeper/ck-protocol/commit/5b46dc588774725ca3a185b252d8023a0d01fbb3))
* add the block bluetooth setting ([#20](https://github.com/contest-keeper/ck-protocol/issues/20)) ([2eb5fa2](https://github.com/contest-keeper/ck-protocol/commit/2eb5fa2a38f28f9e92fa9f6687bb962d8d12b3cb))
* add the event envelope and the chain check ([#11](https://github.com/contest-keeper/ck-protocol/issues/11)) ([2503ab9](https://github.com/contest-keeper/ck-protocol/commit/2503ab9fbb3be77089307adb5cbf9ff83469cd13))
* add the machine number and the computer name to the stick config ([#10](https://github.com/contest-keeper/ck-protocol/issues/10)) ([abf69fa](https://github.com/contest-keeper/ck-protocol/commit/abf69fab780bb3d12ab73b18e3c4c99593a9aa5f))
* add the network event kind ([#14](https://github.com/contest-keeper/ck-protocol/issues/14)) ([4aa1e0f](https://github.com/contest-keeper/ck-protocol/commit/4aa1e0fcc12b80b30382060351802acbd4231444))
* add the recording upload settings ([#22](https://github.com/contest-keeper/ck-protocol/issues/22)) ([85b714d](https://github.com/contest-keeper/ck-protocol/commit/85b714dab95bb5d03aa140e6db9d87c990443474))
* add the wifi setting with a hidden password ([#21](https://github.com/contest-keeper/ck-protocol/issues/21)) ([691bd74](https://github.com/contest-keeper/ck-protocol/commit/691bd74661c960ebfe8f7139a895347c4e298414))
* define the CKCONFIG config file and schema 2 ([#23](https://github.com/contest-keeper/ck-protocol/issues/23)) ([d5039ad](https://github.com/contest-keeper/ck-protocol/commit/d5039ad2b82749c8d35c21f1dc6202a14a3aa129))


### Bug Fixes

* repair the dot entries fatfs writes so Linux fsck leaves the EFI partition alone ([#9](https://github.com/contest-keeper/ck-protocol/issues/9)) ([e569104](https://github.com/contest-keeper/ck-protocol/commit/e569104d48c803b42dc6148819ece612f8ae88ac))
