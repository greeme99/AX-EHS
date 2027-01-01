// AX-EHS 사용자 가이드 데이터 (STD-UI-10): E2E 시나리오와 Playbook. 사용설명서는 guidesRegistry 의 MANUAL_TOPICS 를 쓴다.
// 2027-01-01 개발 환경 실제 화면에서 따라 해 확인한 내용만 '통과·수정됨'으로 적는다.
import type { PbBook } from "@/components/PlaybookBoard";
import { PLAYBOOKS, type ScreenLink } from "@/data/guidesRegistry";

const SAFETY: ScreenLink = { label: "안전·보건", to: "/safety" };
const INCIDENTS: ScreenLink = { label: "사고·CAPA", to: "/incidents" };
const CHEMICALS: ScreenLink = { label: "화학물질·SDS", to: "/chemicals" };
const ENVIRONMENT: ScreenLink = { label: "환경·ESG", to: "/environment" };
const MONITORING: ScreenLink = { label: "현장 관제·점검", to: "/monitoring" };
const COMPLIANCE: ScreenLink = { label: "법령·ISO", to: "/compliance" };

export type E2eScenario = {
  id: string;
  division: string;
  title: string;
  path: ScreenLink[];
  steps: string[];
  expected: string;
  actual: string;
  status: "통과" | "수정됨" | "미확인";
};

export const E2E_SCENARIOS: E2eScenario[] = [
  {
    id: "E2E-01", division: "안전·보건", title: "위험성평가 8단계 승인 흐름", path: [SAFETY],
    steps: [
      "위험성 평가를 등록하고 AI 초안을 추가한다.",
      "검토 전에 → PARTICIPATION 을 눌러 차단되는지 본다.",
      "상세 입력에서 AI 제안 검토, 대책·담당자·기한·증빙, 잔여 위험, 근로자 참여 4단계를 저장한다.",
      "단계 버튼으로 VERIFIED 까지 전이한 뒤 작성자 계정으로 → APPROVED 를 눌러 본다.",
    ],
    expected: "조건을 갖추기 전에는 전이가 막히고, 작성자는 스스로 승인할 수 없다.",
    actual: "DRAFT→VERIFIED 전이, 작성자 승인 차단 확인. 수정: 검토·참여 입력 화면 없음, 가드를 건너뛰는 '빠른승인'(API 포함) 제거, 승인·종결 후 수정 차단.",
    status: "수정됨",
  },
  {
    id: "E2E-02", division: "안전·보건", title: "일일 TBM · 고위험 작업허가(PTW)", path: [SAFETY],
    steps: ["TBM 주제와 참석 인원을 저장한다.", "작업허가를 등록하고 상신 → 승인 → 종료한다."],
    expected: "기록이 저장되고 허가 상태가 CLOSED 가 된다.",
    actual: "TBM 저장, PTW DRAFT→SUBMITTED→APPROVED→CLOSED 확인. 남은 점: TBM 리더가 사번 대신 계정 ID로 보이고, 작업허가는 신청자가 스스로 승인할 수 있다.",
    status: "통과",
  },
  {
    id: "E2E-03", division: "사고·CAPA", title: "아차사고 신고 → CAPA 할당 → 조치 완료", path: [INCIDENTS],
    steps: ["아차사고 제목을 넣고 신고 접수한다.", "시정조치·담당자·기한을 넣고 CAPA 할당한다.", "조치 완료를 누른다."],
    expected: "사고와 CAPA가 저장되고 CAPA 상태가 CLOSED 가 된다.",
    actual: "저장·CLOSED 확인. 수정: 저장 실패가 성공처럼 보이던 문제, 빈 목록에서 데모 사고 상세가 남던 문제, 과거 날짜 기본 기한.",
    status: "수정됨",
  },
  {
    id: "E2E-04", division: "화학물질", title: "화학물질 등록 → 취급 대장 → QR 라벨", path: [CHEMICALS],
    steps: ["품목코드·물질명·CAS를 넣어 등록한다.", "행을 선택해 사용(USE) 20 L 를 기록한다.", "QR 라벨 열기 링크를 확인한다."],
    expected: "등록 물질과 취급 기록이 남고 공개 QR 링크가 생긴다.",
    actual: "등록, USE 20 L 기록, QR 링크 생성 확인. 저장 실패 표시 문제 수정.",
    status: "수정됨",
  },
  {
    id: "E2E-05", division: "환경·ESG", title: "폐기물 인계서 · 배출 실적 · 동적 서식", path: [ENVIRONMENT],
    steps: ["폐기물 명칭을 넣고 인계서를 등록한다.", "온실가스·배출 탭에서 실적을 저장한다.", "동적 법정 서식을 제출하고 승인한다."],
    expected: "세 기록이 저장되고 서식 상태가 APPROVED 가 된다.",
    actual: "인계서 1건, 배출 1건, 서식 APPROVED 확인. 하단 요약은 화면에 다시 들어오면 갱신된다.",
    status: "수정됨",
  },
  {
    id: "E2E-06", division: "현장 관제", title: "설비 점검 FAIL → 경보 → 조치 · 훈련 기록", path: [MONITORING],
    steps: ["설비코드를 넣고 부적합(FAIL)으로 점검 저장한다.", "생긴 경보를 확인(Ack)하고 조치완료한다.", "모의훈련 제목을 넣고 훈련 기록한다."],
    expected: "FAIL 점검이 경보를 만들고 RESOLVED 까지 처리된다.",
    actual: "경보 OPEN→ACK→RESOLVED, 훈련 기록 확인. 수정: 점검 저장 후 경보가 바로 안 보이던 문제.",
    status: "수정됨",
  },
  {
    id: "E2E-07", division: "법령·ISO", title: "D-Day 점검 · ISO 서류 완료", path: [COMPLIANCE],
    steps: ["D-Day 점검을 실행한다.", "지연 서류 한 건을 완료 처리한다."],
    expected: "지연 건수가 줄고 차기 만기일이 계산된다.",
    actual: "지연 2→1 확인.",
    status: "통과",
  },
  {
    id: "E2E-08", division: "외부 연동", title: "법령 동기화 · IoT(MQTT) 경보 · 위험성평가 최종 승인", path: [COMPLIANCE, MONITORING, SAFETY],
    steps: ["법령 동기화를 실행한다.", "센서 값을 MQTT로 보낸다.", "작성자가 아닌 계정으로 승인·종결한다."],
    expected: "실제 법령 개정 감지, 센서 경보, APPROVED→CLOSED.",
    actual: "시험하지 않았다. 법령은 LAW_OC 설정, 승인은 두 번째 계정이 필요하다.",
    status: "미확인",
  },
];

const pbCase = (
  id: string, question: string, path: ScreenLink[], prep: { label: string; value: string }[],
  steps: { text: string; note?: string }[], check: string, meaning: string, decision: string, tips: string[],
) => ({
  id, question, prep, steps, check,
  path: path.map((p) => ({ label: p.label, href: p.to })),
  more: [{ label: "의미", value: meaning }, { label: "의사결정", value: decision }, { label: "현장 착안점", value: tips }],
});

const VERIFIED_BOOK: PbBook = {
  id: "ehs-verified",
  code: "Playbook-01",
  title: "현장에서 바로 따라 하는 3가지",
  summary: "실제 화면에서 확인한 위험성평가·사고·설비 점검 대응 순서입니다.",
  audience: "EHS 담당자, 관리감독자",
  chapters: [
    {
      id: "risk", title: "1. 새 위험요인을 평가할 때", intro: "AI 초안을 검토하고 근로자 참여를 남겨 검증까지 갑니다.",
      cases: [pbCase("EHS-V01", "새 공정의 위험성평가를 만들어 승인 직전까지 올리려면?", [SAFETY],
        [{ label: "시작 상태", value: "로그인한 계정에 안전 등록 권한이 있다." }],
        [
          { text: "평가 제목, 유해·위험 요인, 빈도, 강도를 넣고 등록한다.", note: "DRAFT 행이 생긴다." },
          { text: "AI 초안을 누른다.", note: "검토 전에는 다음 단계가 막힌다." },
          { text: "상세 입력에서 AI 제안 검토 완료, 대책·담당자·기한·증빙·잔여 위험을 넣는다." },
          { text: "근로자 참여를 위험 파악·위험성 결정·대책 수립·이행 후 확인 4단계로 추가하고, 조치 완료를 체크해 저장한다." },
          { text: "→ PARTICIPATION 부터 → VERIFIED 까지 차례로 누른다.", note: "막히면 안내문의 누락 항목을 상세 입력에서 채운다." },
        ],
        "상태가 VERIFIED 이고, 작성자 본인의 → APPROVED 는 거부된다.",
        "AI 초안은 참고용이며 현장 근로자 확인 없이는 다음 단계로 갈 수 없습니다.",
        "승인은 작성자가 아닌 승인 권한자에게 넘깁니다.",
        ["승인 후에는 내용을 고칠 수 없습니다. 근로자 결과 공유를 기록한 뒤 종결합니다."])],
    },
    {
      id: "incident", title: "2. 아차사고가 났을 때", intro: "신고하고 시정조치를 끝냅니다.",
      cases: [pbCase("EHS-V02", "아차사고를 발견했다. 신고부터 시정조치 완료까지 어떻게 남기나?", [INCIDENTS],
        [{ label: "시작 상태", value: "상단에서 해당 사업장을 선택했다." }],
        [
          { text: "구분(아차사고)과 요약 제목을 넣고 신고 접수한다.", note: "목록 맨 위에 REPORTED 로 보인다." },
          { text: "사고 행을 선택하고 시정조치 내용, 담당자 사번, 기한을 넣어 CAPA 할당한다.", note: "OPEN CAPA 가 생긴다." },
          { text: "조치가 끝나면 조치 완료를 누른다.", note: "CAPA 가 CLOSED 가 된다." },
        ],
        "등록 CAPA 가 CLOSED 이고 아차사고 발굴 건수에 반영된다.",
        "아차사고 기록은 실제 사고를 막는 선행 지표입니다.",
        "중대재해처벌법 보고 대상이면 접수할 때 표시하고 책임자에게 바로 알립니다.",
        ["빨간 '저장하지 못했습니다' 안내가 보이면 저장되지 않은 것입니다. 다시 로그인하거나 권한을 확인합니다."])],
    },
    {
      id: "inspect", title: "3. 설비 점검에서 부적합이 나왔을 때", intro: "경보를 만들고 조치 완료까지 닫습니다.",
      cases: [pbCase("EHS-V03", "소화설비 점검이 부적합이다. 경보를 남기고 닫으려면?", [MONITORING],
        [{ label: "테스트 데이터", value: "설비코드 E2E-AGE-01, 특수 소화설비" }],
        [
          { text: "설비코드와 설비 유형을 넣고 부적합(FAIL)을 선택해 점검 저장한다.", note: "OPEN 경보가 1건 생긴다." },
          { text: "담당자가 확인(Ack)을 누른다.", note: "ACK 가 된다." },
          { text: "현장 조치 후 조치완료를 누른다.", note: "RESOLVED 가 된다." },
        ],
        "활성 경보가 0건이고 점검 이력에 FAIL 이 남는다.",
        "부적합 점검은 기록으로 끝내지 않고 경보로 추적합니다.",
        "방호 기능이 없어지면 해당 구역 작업 중지 여부를 판단합니다.",
        ["조치 후 재점검 결과를 PASS 로 다시 남깁니다."])],
    },
  ],
};

const REFERENCE_CHAPTERS = [
  { id: "prevent", title: "1. 위험 예방과 법규 대응", intro: "위험성평가 승인 통제와 중대재해처벌법·ISO 의무 이행을 확인합니다.", ids: ["PB-01", "PB-02"] },
  { id: "field", title: "2. 현장 관제와 화학물질", intro: "센서 경보 전파와 MSDS QR 라벨 차단을 확인합니다.", ids: ["PB-03", "PB-04"] },
  { id: "report", title: "3. 지표 보고와 감사 대응", intro: "고객사 감사에 필요한 안전지표와 규제 준수율을 추출합니다.", ids: ["PB-05"] },
];

const REFERENCE_BOOKS: PbBook[] = PLAYBOOKS.map((b) => {
  const toCase = (s: (typeof b.scenarios)[number]) => ({
    id: s.id,
    question: s.question,
    path: s.path.map((p) => ({ label: p.label, href: p.to })),
    prep: [
      { label: "테스트 데이터", value: s.datasets.map((d) => `${d.label} (${d.note})`).join(" / ") },
      { label: "시작 상태", value: s.setup },
    ],
    steps: s.steps.map((text) => ({ text })),
    check: s.result,
    more: [{ label: "의미", value: s.meaning }, { label: "의사결정", value: s.decision }, { label: "현장 착안점", value: s.tips }],
  });
  const grouped = REFERENCE_CHAPTERS.map((c) => ({ ...c, cases: b.scenarios.filter((s) => c.ids.includes(s.id)).map(toCase) }));
  const rest = b.scenarios.filter((s) => !REFERENCE_CHAPTERS.some((c) => c.ids.includes(s.id))).map(toCase);
  return {
    id: b.id,
    code: "Playbook-02",
    title: "업무별 참고 사례",
    summary: `${b.summary} (이번 화면 검증 대상은 아닙니다.)`,
    audience: b.audience,
    chapters: [...grouped, { id: "etc", title: "기타 사례", intro: "", cases: rest }].filter((c) => c.cases.length),
  };
});

export const PLAYBOOK_BOOKS: PbBook[] = [VERIFIED_BOOK, ...REFERENCE_BOOKS];
