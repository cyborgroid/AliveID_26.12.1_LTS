# 1단계 하드웨어 점검 보고서

- 점검일: 2026-12-20
- 기기: Lenovo Legion Pro 5 16IAX10H (83LU), Intel Arrow Lake + NVIDIA GeForce RTX 5070 Ti Laptop GPU 12 GB (PCI 10de:2f58), RAM 30 GiB, Samsung NVMe 1 TB
- OS: Ubuntu 24.04.5 LTS, 커널 7.0.0-44-generic (HWE), GNOME on Wayland
- 다시 점검하려면: `aliveid doctor` (JSON은 `aliveid doctor --json`). 처음 점검은 bash 스크립트로 했고, 같은 날 Rust로 옮겼어요.

## 결과

| 결과 | 항목 | 상세 |
|---|---|---|
| OK   | 기기 | Legion Pro 5 16IAX10H (83LU) |
| OK   | OS / 커널 | Ubuntu 24.04.5 LTS / 7.0.0-44-generic |
| OK   | 내장 그래픽 (Intel) | i915/xe 드라이버 로드됨 |
| FAIL | 외장 그래픽 (NVIDIA) | 커널 7.0.0-44-generic 용 모듈 없음 (설치된 드라이버: nvidia-driver-595-open) → aliveid nvidia-fix |
| OK   | 그래픽 전환 모드 | prime-select: on-demand |
| OK   | 내장 화면 | 현재 2560x1600@240Hz / 지원 주사율: 59Hz 60Hz 240Hz  |
| OK   | Wi-Fi | wlp130s0 connected |
| WARN | 블루투스 | 장치 있음, 소프트웨어로 꺼져 있음 (설정에서 켜면 됨) |
| OK   | 사운드 출력 | HDA Intel PCH Analog Stereo [vol: 0.31 MUTED] |
| OK   | 성능 모드 | 현재 balanced / 선택지: low-power balanced performance max-power custom |
| OK   | 팬 | fan1=2000rpm fan2=1900rpm  |
| OK   | CPU 온도 | 패키지 48°C |
| WARN | 배터리 충전 한도 | 보호 모드 꺼짐 → 2단계에서 기본 켜기 예정 |
| WARN | 키보드 RGB | ITE 8258 (048d:c195) 인식됨, 리눅스 제어 도구 미설치 → 2단계 |
| OK   | 배터리 | 100% Full, 건강도 102% |
| OK   | 가상화 (VT-x) | 지원 |
| OK   | 도구: steam | 설치됨 |
| OK   | 도구: wine | 설치됨 |
| OK   | 도구: qemu-system-x86_64 | 설치됨 |
| WARN | 도구: virt-manager | 미설치 |
| OK   | 도구: cubic | 설치됨 |

합계: OK 16 · WARN 4 · FAIL 1

## 조치할 것

### 1. NVIDIA 외장 그래픽이 꺼져 있음 (FAIL → 해결됨)

> **2026-12-20 해결:** NVIDIA 모듈 설치 스크립트를 실행하고 재부팅. GPU는 NVIDIA GeForce RTX 5070 Ti Laptop GPU(12 GB), 드라이버 595.112.07, CUDA 13.2. 쉬는 동안 P8 상태로 약 3W를 써서, on-demand 전환이 제대로 동작해요. 재점검 결과는 OK 17 · WARN 4 · FAIL 0이에요.

커널이 7.0.0-44로 업데이트됐는데, 이 커널에 맞는 NVIDIA 모듈 패키지(`linux-modules-nvidia-595-open-7.0.0-44-generic`)가 설치되지 않았어요. -38, -43 커널용 모듈만 있어요. 그래서 지금은 RTX가 동작하지 않고 Intel 내장 그래픽만 쓰고 있어요. 게임과 CUDA가 모두 영향을 받아요.

패키지는 Ubuntu 저장소에 이미 올라와 있어요. 다음을 실행한 뒤 재부팅하면 돼요.

```bash
aliveid nvidia-fix   # 처음엔 bash 스크립트로 고쳤고, 지금은 이 명령이 같은 일을 해요
```

같은 일이 커널 업데이트 때마다 반복되지 않게 하는 방법은 2단계 과제로 남겨요(AliveID OS 업데이트가 커널과 NVIDIA 모듈을 항상 짝으로 올리도록).

### 2. 2단계로 넘길 것 (WARN)

| 항목 | 현재 | 2단계 계획 |
|---|---|---|
| 배터리 충전 한도 | 보호 모드 꺼짐 | `ideapad_acpi`의 `conservation_mode`를 기본 1로 (약 80% 충전) |
| 키보드 RGB | ITE 8258 컨트롤러(048d:c195) 인식, 제어 도구 없음 | 커뮤니티 도구 조사 후 AliveID 기본 색상 적용 |
| 블루투스 | 하드웨어 정상, 소프트웨어로 꺼짐 | 사용자가 설정에서 켜면 됨, 조치 불필요 |
| virt-manager | 미설치 | 3단계 윈도우 가상머신 준비 때 설치 |

## 좋은 소식 (2단계에 바로 쓸 수 있는 것)

- **성능 모드**: 커널 기본 드라이버로 `low-power / balanced / performance / max-power / custom`을 모두 바꿀 수 있어요(`/sys/firmware/acpi/platform_profile`). 별도 드라이버 없이 2단계의 "조용함/균형/성능" 전환을 만들 수 있어요.
- **팬**: `lenovo_wmi_other` 드라이버가 팬 두 개의 회전 속도를 읽어 줘요.
- **화면 주사율**: 2560x1600에서 240Hz와 60Hz를 모두 지원해요. 배터리일 때 60Hz로 낮추는 계획을 그대로 쓸 수 있어요.
- **그래픽 전환**: `prime-select`가 이미 `on-demand`(평소 Intel, 필요할 때 RTX)예요.
- **배터리**: 건강도 102%로 새것 상태예요. 지금부터 충전 한도를 켜 두면 좋아요.
- **3단계 준비물**: 가상화(VT-x), Steam, Wine, QEMU, Cubic이 이미 설치돼 있어요.
