Controls 는 설정 행 오른쪽에 들어가는 작은 컨트롤 묶음입니다 (키트의 checkbox, toggler, enum, key, slider).

- 공통: `notch-sm`(2px) 계단형 모서리 + `shadow-control`. 테두리와 하이라이트는 없습니다.
- **체크박스** 14×14: 꺼짐 `bevel-light`, 켜짐 `accent` + `on-accent` 체크 표시.
- **토글** 24×14, 노브 10×10: 꺼짐 `bevel-light` 바탕 + 왼쪽 `ink-muted` 노브, 켜짐 `ink` 바탕 + 오른쪽 `accent` 노브. 모듈 켜기/끄기에만 씁니다.
- **선택지(segmented)**: 같은 너비 칸을 `space-0` 간격으로 붙입니다. 선택 `accent` + `on-accent`, 나머지 `bevel-light` + `ink-muted`. 위에 "이름 … 2 / 3" 처럼 선택 위치를 `small` 로 표시합니다. 적용 방식, 픽셀 도구, 축(x/y/z) 선택에 씁니다.
- **키 칩**: 단축키를 보여 줍니다. 미지정 "없음" 은 `bevel-light`, 지정은 `accent`.
- **슬라이더**: 4px 트랙 `bevel-light`, 채움 `accent`, 8×8 손잡이 `ink`. 값은 행 오른쪽 위에 `small` 로 표시합니다(확대 배율, 애니메이션 속도).
- **사용자가 제공하는 것**: 현재 값, 바뀔 때의 동작, 비활성 여부.
