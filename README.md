# AliveID OS

![AliveID OS](docs/images/wordmark.png)

AliveID = **Alive Identity**. Ubuntu LTS 위에 우분투, 맥, 윈도우의 장점을 계층별로 쌓은 리믹스 OS예요. 공식 지원 기기는 **Lenovo Legion Pro 5 16IAX10H** 한 대뿐이에요. 지원 기기를 하나로 좁혀서 맥처럼 매끄럽게 만드는 게 목표예요.

폴더 이름의 `26.12.1_LTS`는 2026년 12월 첫 버전이고, Ubuntu 24.04 LTS 기반이라는 뜻이에요.

| 계층 | 가져올 장점 | 구현 방법 |
|---|---|---|
| 기반 | 우분투: 무료, 안정성, 개발 환경 | Ubuntu LTS 리믹스 |
| 하드웨어 | 맥: 한 기기에 맞춘 최적화 | Legion Pro 5 한 기종만 지원 |
| 호환성 | 윈도우: 게임, 프로그램 | Proton, Wine, 윈도우 가상머신 |
| 사용감 | 맥: 일관된 UI | 통합 설정 앱, 독, 통합 검색창 |
| 생태계 | 맥: 기기 간 연동 | 휴대폰 연동(KDE Connect 계열) |

## 진행 상황 (2026-12-20 기준)

- [x] **0단계 준비**: 대상 기기에 Ubuntu 24.04.5 LTS(커널 7.0 HWE) 설치 완료
- [ ] **1단계 베이스 OS**
  - [x] 하드웨어 점검 `aliveid doctor`: 정상 18 · 주의 4 · 문제 0 ([보고서](docs/01-hardware-report.md))
  - [x] NVIDIA 커널 모듈 불일치 해결 (RTX 5070 Ti Laptop GPU, 드라이버 595.112.07)
  - [x] ISO에 넣을 패키지 `aliveid-core`, `aliveid-branding` 완성
  - [ ] Cubic으로 AliveID OS 0.1 ISO 만들기 ([안내](docs/03-iso-build.md))
- [ ] **2단계 하드웨어 최적화**
  - [x] 성능 모드 조용함 · 균형 · 성능 (`aliveid mode`)
  - [x] 어댑터를 꽂고 뽑을 때 자동 전환: 성능 모드와 화면 240Hz ↔ 60Hz (`aliveid-powerd`)
  - [x] 배터리 충전 한도 80%, 기본으로 켜짐 (`aliveid charge-limit`)
  - [x] NVIDIA 가드: 커널 업데이트 뒤 모듈이 없으면 로그인할 때 알림, 버튼 하나로 복구
  - [ ] 키보드 RGB (ITE 8258, 048d:c195)
  - [ ] CPU 전력 한도 세부 조절 (펌웨어 속성은 확인됨: PL1 50~135W, PL2 55~210W)
- [ ] **3단계 윈도우 호환성**
  - [x] 게임 설치 전 호환성 확인 (ProtonDB + AreWeAntiCheatYet, `aliveid game-check`)
  - [ ] 윈도우 가상머신, Bottles
- [ ] **4단계 맥 같은 사용감**
  - [x] 통합 설정 앱 첫 버전 (C#, GTK4/libadwaita)
  - [ ] 통합 검색창
- [ ] **5단계 생태계와 배포**
  - [x] 로고, 워드마크, 부팅 화면(Plymouth 테마)
  - [x] GRUB 부팅 메뉴 테마: "AliveID OS" 항목, 한글 글꼴, 로고 배경
  - [ ] 휴대폰 연동, OSTree, ISO 공개

개발 일지: [docs/02-dev-log-2026-12-20.md](docs/02-dev-log-2026-12-20.md)

## 설정 앱

| 개요 | 전원 |
|---|---|
| ![개요](docs/images/settings-overview.png) | ![전원](docs/images/settings-power.png) |
| **게임** | **점검** |
| ![게임](docs/images/settings-games.png) | ![점검](docs/images/settings-doctor.png) |

GRUB 부팅 메뉴와 부팅 화면(레이아웃 미리보기):

![GRUB 메뉴](docs/images/grub-preview.png)


![부팅 화면](docs/images/boot-preview.png)

## 구조

시스템 계층은 **Rust**, 사용자 화면은 **C#**으로 나눴어요. 둘은 `aliveid --json` 출력으로만 연결돼요. 하드웨어 로직은 Rust 한 곳에만 있어요.

```
┌───────────────────────────┐     aliveid --json      ┌──────────────────────────────────┐
│ AliveID 설정 (C#, .NET 10) │ ──────────────────────▶ │ aliveid CLI (Rust)               │
│ GTK4 / libadwaita, GirCore │                         │  └ aliveid-core (Rust 라이브러리)│
└───────────────────────────┘                         │     sysfs · D-Bus(zbus) · HTTP    │
                                                      └──────────────┬───────────────────┘
┌──────────────────────────────┐   같은 라이브러리                    │ pkexec (polkit)
│ aliveid-powerd (Rust, 사용자) │ ◀──────────────────                  ▼
│ UPower OnBattery 감시         │                       ┌──────────────────────────────────┐
└──────────────────────────────┘                       │ root 도우미 (Rust, 외부 의존성 0)  │
                                                       │ aliveid-charge-limit (암호 없음)  │
                                                       │ aliveid-nvidia-fix (관리자 암호)  │
                                                       └──────────────────────────────────┘
```

| 기능 | 쓰는 인터페이스 | root 필요 |
|---|---|---|
| 성능 모드 | power-profiles-daemon D-Bus → 펌웨어 `platform_profile` | 아니요 |
| 화면 주사율 | GNOME Mutter `DisplayConfig` D-Bus (내장 화면만 바꿈) | 아니요 |
| 전원 감지 | UPower `OnBattery` 속성 변경 신호 | 아니요 |
| 충전 한도 | `BAT0/charge_types` = `Long_Life` (없으면 `ideapad_acpi/conservation_mode`) | 예 (polkit, 암호 없음) |
| NVIDIA 복구 | `linux-modules-nvidia-<branch>-<kernel>` 설치 | 예 (관리자 암호) |
| 게임 확인 | Steam 검색, ProtonDB, AreWeAntiCheatYet (하루 캐시) | 아니요 |

## 빌드와 설치

필요한 것: Rust 1.85 이상, .NET 10 SDK, `libgtk-4-1`, `libadwaita-1-0`

```bash
cargo test --workspace                      # Rust 단위 테스트 10개
cargo run -p aliveid -- status              # 설치 없이 바로 실행
cargo run -p aliveid -- doctor
cargo run -p aliveid -- game-check elden ring
dotnet run --project apps/AliveID.Settings  # 설정 앱 (target/debug/aliveid를 찾아서 씀)

./packaging/build-deb.sh                    # dist/에 .deb 두 개 생성
sudo apt install ./dist/aliveid-core_0.1.1_amd64.deb ./dist/aliveid-branding_0.1.1_all.deb
systemctl --user start aliveid-powerd       # 이번 세션에서 바로 시작 (다음 로그인부터는 자동)
```

`aliveid-core`를 설치하면 충전 한도가 **켜진 상태로** 시작해요(약 80%). 끄려면 `aliveid charge-limit off`를 실행하거나 설정 앱에서 끄면 돼요.
`aliveid-branding`을 설치하면 GRUB 메뉴와 부팅 화면이 AliveID로 바뀌어요(initramfs와 grub.cfg를 다시 만들어요). GRUB 설정은 `/etc/default/grub.d/aliveid.cfg`에 따로 두고, `grub-install`이 읽는 `/etc/default/grub`은 건드리지 않아요. 그래서 EFI 부팅 경로(`EFI/ubuntu`)는 바뀌지 않아요. 패키지를 지우면 원래 Ubuntu 메뉴로 돌아가요.

## CLI

```
aliveid status                     기기 상태 한눈에 보기
aliveid doctor                     하드웨어 점검 (문제가 있으면 종료 코드 2)
aliveid mode [quiet|balanced|performance]
aliveid refresh [60|240|max] [--verify]
aliveid charge-limit [on|off]
aliveid config [set <키> <값> | reset]
aliveid game-check <이름 또는 Steam 앱 ID>
aliveid nvidia-fix
```
모든 명령에 `--json`을 붙일 수 있어요.

## 폴더

```
crates/aliveid-core     Rust 라이브러리 (hw, power, display, nvidia, games, doctor, config, status)
crates/aliveid          Rust CLI
crates/aliveid-powerd   Rust 사용자 서비스
crates/aliveid-helpers  Rust root 도우미 (std만 사용)
crates/xtask            빌드 작업 (cargo xtask branding: SVG → PNG, GRUB 글꼴)
apps/AliveID.Settings   C# 설정 앱
data/                   systemd 유닛, polkit 정책, .desktop
branding/               로고 SVG, Plymouth 테마, GRUB 테마
packaging/build-deb.sh  .deb 빌드
docs/                   점검 보고서, 개발 일지, ISO 안내
```
