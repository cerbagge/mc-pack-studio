Chip 은 대상 버전, 열린 팩, 기능 지원 상태를 짧게 보여 주는 채움형 작은 블록입니다 (키트의 키 칩·선택지와 같은 모양).

- 공통: `notch-sm`(2px) 계단형 모서리, `shadow-control`, 글자 `small`, 높이 22px. 테두리만 있는 칩은 쓰지 않습니다.
- **종류**: 주의 `.mps-chip--warn`(`gold` 채움 + `surface-0` 글자), 정보 `.mps-chip`(`cyan` 채움 + `surface-0` 글자), 완료 `.mps-chip--ok`(`accent` 채움 + `on-accent` 글자), 보조 `.mps-chip--muted`(`bevel-light` 채움 + `ink` 글자).
- **사용자가 제공하는 것**: 2~4 단어 라벨. 상태 칩은 반드시 "완료", "주의" 같은 단어로 시작합니다.
- 사이드바 맨 아래에 열린 팩, 대상 버전(`Java 26.3 · format 97.1`), jar 를 세로로 쌓습니다.
