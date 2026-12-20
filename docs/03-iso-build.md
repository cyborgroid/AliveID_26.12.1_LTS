# AliveID OS 0.1 설치 ISO 만들기 (Cubic)

Cubic은 이 기기에 이미 설치되어 있어요. Ubuntu 공식 ISO를 열어서 안에 AliveID 패키지를 넣고, 새 ISO로 다시 만드는 방식이에요.

## 준비

1. Ubuntu 24.04.5 Desktop ISO 받기: https://releases.ubuntu.com/24.04/
2. AliveID 패키지 빌드: `./packaging/build-deb.sh` → `dist/` 안에 .deb 두 개
3. 작업 폴더: `~/cubic/aliveid-0.1` (ISO 크기의 약 3배, 20GB 정도 비워 두기)

## Cubic에서

1. **Project**: 작업 폴더를 고르고, 원본 ISO로 Ubuntu 24.04.5를 골라요.
   - Volume ID: `AliveID OS 0.1`
   - Release: `26.12.1 LTS`
   - Disk name: `AliveID OS 0.1 "Alive Identity"`
2. **Terminal** (가상 루트 환경): 창 위의 '복사' 버튼으로 `dist/*.deb`를 넣은 뒤 실행해요.

```bash
apt update
# 이 기기의 기본 구성: HWE 커널 + 그 커널용 NVIDIA 모듈(오늘 겪은 불일치를 처음부터 막기)
apt install -y linux-generic-hwe-24.04 nvidia-driver-595-open linux-modules-nvidia-595-open-generic-hwe-24.04
# AliveID
apt install -y ./aliveid-core_0.1.1_amd64.deb ./aliveid-branding_0.1.1_all.deb
# 3단계 호환성 기본 탑재 (Steam은 multiverse)
add-apt-repository -y multiverse && apt update
apt install -y steam-installer wine64 virt-manager
rm -f ./*.deb
apt clean
```

3. **Kernel**: 목록에서 7.0 HWE 커널을 골라요(가장 높은 버전).
4. **Compression**: 기본값(zstd)으로 두고 **Generate**를 눌러요.

## 확인

1. 만들어진 ISO를 USB에 굽기: `sudo dd if=AliveID-OS-0.1.iso of=/dev/sdX bs=4M status=progress` (sdX는 `lsblk`로 꼭 확인하세요)
2. 노트북을 USB로 라이브 부팅해서 확인할 것
   - GRUB 메뉴에 "AliveID OS GNU/Linux"가 AliveID 테마로 나오는지
   - 부팅 화면이 AliveID 로고로 나오는지
   - `aliveid doctor`에서 문제가 0개인지
   - 어댑터를 뽑으면 60Hz와 조용함 모드로 바뀌는지
   - 앱 목록에 'AliveID 설정'이 있는지

## 다음 버전에서

- 설치 프로그램(Ubiquity/Flutter 설치기)의 슬라이드와 문구를 AliveID로 바꾸기
- `/etc/os-release`는 Ubuntu 패키지(`base-files`)가 관리해요. 직접 고치지 말고 `aliveid-branding`에 `lsb-release` 쪽 설명만 덧붙이는 방식 검토하기
- GNOME 기본 설정(독 위치, 테마, 글꼴)을 `aliveid-desktop` 패키지의 gschema override로 넣기
