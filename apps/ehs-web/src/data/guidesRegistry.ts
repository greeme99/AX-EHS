// AX-EHS 현장 플레이북(업무 사례)과 화면별 사용설명서(목적·용어·지식)를 분리해 관리하는 데이터 레지스트리다.

export type ScreenLink = { label: string; to: string };
export type DemoDataset = { id: string; label: string; note: string };

export type ManualTopic = {
  id: string;
  title: string;
  purpose: string;
  path: ScreenLink[];
  steps: string[];
  terms: { term: string; meaning: string }[];
  knowledge: string[];
};

export type PlaybookScenario = {
  id: string;
  question: string;
  path: ScreenLink[];
  datasets: DemoDataset[];
  setup: string;
  steps: string[];
  result: string;
  meaning: string;
  decision: string;
  tips: string[];
};

export type Playbook = {
  id: string;
  code: string;
  title: string;
  summary: string;
  audience: string;
  scenarios: PlaybookScenario[];
};

export const MANUAL_TOPICS: ManualTopic[] = [
  {
    id: "MAN-HOME",
    title: "EHS 홈 통합 현황판",
    purpose: "국내외 7개 제조사업장(P01~P07)의 법규·사업부 매트릭스와 핵심 지표를 한눈에 확인하고 사업장 컨텍스트를 전환한다.",
    path: [{ label: "EHS 홈", to: "/" }],
    steps: [
      "상단 사업장 드롭다운에서 전체 또는 개별 공장(P01~P07)을 선택한다.",
      "언어 선택기(KO/EN/ZH/VI/ES)로 표시 언어를 전환한다.",
      "매트릭스 카드의 컨텍스트 전환 버튼으로 하위 탭 조회 범위를 고정한다.",
    ],
    terms: [
      { term: "P01~P03 / P04~P07", meaning: "국내 3공장(배터리/의료기기·FPCB/수처리) 및 해외 4공장(중국·베트남·미국·멕시코)" },
      { term: "ax-common.js", meaning: "AX-EP 전사 공통 셸(다크 모드·알림벨·사용자 메뉴)을 제공하는 스크립트(STD-UI-07)" },
    ],
    knowledge: [
      "미로그인 미리보기 모드에서도 화면 구조와 기본 데모 데이터를 확인할 수 있다.",
      "Keycloak PKCE S256 로그인 완료 시 실 DB(:4150)와 실시간 연동된다.",
    ],
  },
  {
    id: "MAN-SAFETY",
    title: "안전·보건 (위험성평가 8단계·TBM·PTW)",
    purpose: "공정별 위험성평가 8단계 승인 워크플로우, 일일 TBM, 고위험 작업허가(PTW)를 관리한다.",
    path: [
      { label: "EHS 홈", to: "/" },
      { label: "안전·보건", to: "/safety" },
    ],
    steps: [
      "위험성평가 탭에서 신규 평가를 등록하거나 DRAFT 건에 AI 초안을 추가한다.",
      "상세 입력에서 AI 제안 검토, 대책·담당자·기한·증빙, 잔여 위험, 근로자 참여를 저장한다.",
      "근로자 4단계 참여·대책·증빙 조건을 충족한 뒤 다음 단계 전이 버튼을 실행한다.",
      "작업허가(PTW) 탭에서 신청 → SUBMITTED → APPROVED → CLOSED 상태를 전이한다.",
    ],
    terms: [
      { term: "rev (낙관적 버전)", meaning: "동시 수정 충돌 시 HTTP 409를 반환해 덮어쓰기를 막는 서버 관리 정수" },
      { term: "SoD (직무분리)", meaning: "위험성평가 작성자와 최종 승인자(APPROVED)가 동일할 수 없는 통제 규칙" },
    ],
    knowledge: [
      "AI 초안은 review=PENDING 상태로 저장되며 사람 검토 전에는 PARTICIPATION 전이가 차단된다.",
      "승인 경로는 8단계 전이뿐이며, 승인 후에는 근로자 결과 공유만 기록할 수 있고 종결 후에는 수정할 수 없다.",
      "API 키(GEMINI_API_KEY) 미설정 시 AI 초안은 simulation 모드로 동작한다.",
    ],
  },
  {
    id: "MAN-INCIDENTS",
    title: "사고·CAPA (5-Why·LTIR/TRIR)",
    purpose: "사고·아차사고 신고, CAPA 시정조치 할당·완료, 글로벌 안전지표(LTIR/TRIR) 집계를 수행한다.",
    path: [
      { label: "EHS 홈", to: "/" },
      { label: "사고·CAPA", to: "/incidents" },
    ],
    steps: [
      "사고·아차사고를 등록하면 Outbox 이벤트가 자동 발행된다.",
      "사고 행을 선택해 CAPA 담당자·기한을 할당하고 조치 완료(CLOSED)로 전환한다.",
      "하단 안전지표 바에서 TRIR·LTIR·아차사고 건수·누적 휴업일수를 확인한다.",
    ],
    terms: [
      { term: "TRIR", meaning: "총 기록재해율 = (기록재해 건수 × 200,000) / 총 노출 근로시간" },
      { term: "LTIR", meaning: "휴업재해율 = (휴업재해 건수 × 200,000) / 총 노출 근로시간" },
    ],
    knowledge: [
      "현장 사진·조사서 증적은 공통 AttachmentPanel(MIME 화이트리스트·10MiB·SHA-256)로 관리한다.",
    ],
  },
  {
    id: "MAN-CHEMICALS",
    title: "화학물질·SDS & QR 라벨",
    purpose: "화학물질 인벤토리, 입출고·취급 대장, SDS PDF 첨부, QR 경고표지 링크·재발급을 관리한다.",
    path: [
      { label: "EHS 홈", to: "/" },
      { label: "화학물질·SDS", to: "/chemicals" },
    ],
    steps: [
      "물질을 선택해 입고(IN)·사용(USE)·폐기(DISPOSE) 수량을 기록한다.",
      "QR 라벨 열기 링크로 무인증 공개 경고표지(/msds-view)를 확인한다.",
      "라벨 분실·유출 시 QR 재발급 버튼으로 기존 토큰을 즉시 무효화한다.",
    ],
    terms: [
      { term: "REACH SVHC", meaning: "유럽 화학물질 규제상 고위험성 우려물질 여부 플래그" },
      { term: "qr_token", meaning: "내부 마스터 ID와 분리된 16~40자 랜덤 공개 조회 토큰" },
    ],
    knowledge: [
      "공개 QR API는 사번·이메일·내부 사용자 ID를 절대 노출하지 않으며 IP당 분당 60회로 제한된다.",
    ],
  },
  {
    id: "MAN-ENVIRONMENT",
    title: "환경·ESG (폐기물·배출·동적 서식)",
    purpose: "폐기물 인계서, 대기·수질·Scope 1·2 배출, JSON 동적 법정 서식, 고객사 감사 요약을 관리한다.",
    path: [
      { label: "EHS 홈", to: "/" },
      { label: "환경·ESG", to: "/environment" },
    ],
    steps: [
      "폐기물 인계서와 배출 실적을 등록하고 필요 시 CSV(UTF-8 BOM)로 내보낸다.",
      "동적 법정 서식 5종 중 하나를 선택해 제출하고 승인/반려 검토를 수행한다.",
      "하단 감사 바에서 RoHS 적합률과 ISO 서류 준수율을 확인한다.",
    ],
    terms: [
      { term: "JSON 동적 서식", meaning: "국가·법규별 양식을 코드 하드코딩 대신 JSON 스키마로 검증·저장하는 구조" },
    ],
    knowledge: [
      "EIS 연계용 KPI 집계는 /api/v1/ehs/analytics/kpi 및 publish Outbox 이벤트로 발행된다.",
    ],
  },
  {
    id: "MAN-MONITORING",
    title: "현장 관제·점검 & 비상대응 훈련",
    purpose: "IoT 센서(MQTT)·AI CCTV 경보 조치(Ack/Resolve), 설비 점검, 비상대응 훈련 이력을 관리한다.",
    path: [
      { label: "EHS 홈", to: "/" },
      { label: "현장 관제·점검", to: "/monitoring" },
    ],
    steps: [
      "OPEN/ACK 경보를 확인(Ack)하고 현장 조치 후 완료(Resolve)한다.",
      "특수 소화설비·클린룸 점검에서 FAIL 등록 시 자동 경보·Outbox가 발행되는지 확인한다.",
      "하단 비상 대응 패널에서 열폭주·화학물질 누출 등 모의훈련 결과를 기록한다.",
    ],
    terms: [
      { term: "ehs/{plant}/{machine}/{metric}", meaning: "ax-ehs-ingest(rumqttc)가 구독하는 표준 MQTT 토픽 규칙" },
    ],
    knowledge: [
      "임계치 초과는 ax-ehs-ingest(:4151)에서 비동기 처리해 웹 API(:4150)와 장애를 격리한다.",
    ],
  },
  {
    id: "MAN-COMPLIANCE",
    title: "법령·ISO 자동알림 & SAPA 자가진단",
    purpose: "법령 개정 감지·AI 요약, ISO 45001/14001 주기 만기 관리, 중대재해처벌법 제4·5조 자가진단을 수행한다.",
    path: [
      { label: "EHS 홈", to: "/" },
      { label: "법령·ISO", to: "/compliance" },
    ],
    steps: [
      "ISO 법정서류 탭에서 완료(정책 B 고정 주기)와 개정확인(사유 필수)을 구분 처리한다.",
      "법령ID 검수·관리 탭에서 법·시행령·시행규칙을 개별 검색·확정한다.",
      "하단 SAPA 패널에서 증빙 문서를 등록해 실시간 이행률을 갱신한다.",
    ],
    terms: [
      { term: "base_status / law_flag", meaning: "날짜 기반 상태와 법령 개정 플래그를 분리해 동시 발생을 표현하는 2축 필드" },
      { term: "정책 B (고정 주기)", meaning: "지연 완료 시에도 기존 만기일 기준으로 차기 주기를 이동하는 법정 관리 방식" },
    ],
    knowledge: [
      "최초 동기화는 기준선 설정으로 처리해 알림 폭주를 방지한다(알림 0건).",
      "LAW_OC 미설정 시 동기화는 simulation 모드로 안전하게 동작한다.",
    ],
  },
  {
    id: "MAN-MSDS-VIEW",
    title: "QR 공개 MSDS 경고표지",
    purpose: "현장 작업자가 로그인 없이 QR 스캔만으로 화학물질 핵심 유해성과 응급조치를 열람한다.",
    path: [
      { label: "화학물질·SDS", to: "/chemicals" },
      { label: "QR 공개 MSDS", to: "/msds-view" },
    ],
    steps: [
      "화학물질 상세 패널의 QR 라벨 열기 링크(/msds-view?t=토큰)로 접속한다.",
      "신호어, GHS 그림문자 코드(GHS01~09), H/P 문구, 응급조치 요령을 확인한다.",
    ],
    terms: [
      { term: "화이트리스트 응답", meaning: "화학물질 공개 필수 필드만 허용하고 개인정보를 원천 차단하는 API 설계" },
    ],
    knowledge: [
      "본 QR 화면은 보조 수단이며 법정 경고표시와 비치본 MSDS 원문을 함께 유지해야 한다.",
    ],
  },
];

export const PLAYBOOKS: Playbook[] = [
  {
    id: "playbook-01",
    code: "Playbook-01",
    title: "AX-EHS 현장 실무 플레이북",
    summary: "위험성평가 승인 통제, 중대재해법·ISO 주기 관리, 배터리 열폭주 IoT/MQTT 비상 대응, QR 무효화, ESG 감사 사례집",
    audience: "EHS 담당자 · 공장장 · 안전보건관리책임자",
    scenarios: [
      {
        id: "PB-01",
        question: "AI가 제안한 위험성평가 항목을 검토하지 않고 승인 단계로 넘기려 하면 어떻게 막히는가?",
        path: [
          { label: "EHS 홈", to: "/" },
          { label: "안전·보건", to: "/safety" },
        ],
        datasets: [
          { id: "DS-RA-01", label: "P01 배터리 에이징 룸 위험성평가 초안", note: "빈도 3 × 강도 5 = HIGH (15점)" },
        ],
        setup: "DRAFT 상태 평가 건에서 AI 초안 버튼을 눌러 review=PENDING 항목을 추가한다.",
        steps: [
          "1) → PARTICIPATION 버튼을 클릭해 서버 가드 차단(HTTP 409)을 확인한다.",
          "2) 상세 입력에서 AI 제안 검토 완료를 체크하고 4단계 근로자 참여 기록을 저장한다.",
          "3) 작성자와 다른 승인자로 APPROVED, sharedAt 기록 후 CLOSED 전이를 완료한다.",
        ],
        result: "review=PENDING 잔존 시 PARTICIPATION 전이 차단(GUARD_FAILED), 작성자=승인자 시 APPROVED 차단(SoD).",
        meaning: "AI는 보조 초안일 뿐이며 현장 근로자 참여와 독립 승인자의 검증 없이는 법적 승인 상태가 되지 않는다.",
        decision: "가드 실패 메시지에 표시된 누락 항목(AI 미검토·참여 기록·증빙)을 보완한 뒤 재시도한다.",
        tips: ["동시 편집 시 baseRev 불일치로 409 충돌이 발생하므로 최신 목록을 다시 불러온 뒤 반영한다."],
      },
      {
        id: "PB-02",
        question: "중대재해처벌법 제4·5조 이행률과 ISO 만기 알림 중복 발송 방지가 실제로 동작하는가?",
        path: [
          { label: "EHS 홈", to: "/" },
          { label: "법령·ISO", to: "/compliance" },
        ],
        datasets: [
          { id: "DS-ISO-15", label: "국내 3공장(P01~P03) ISO 초안 15종", note: "DOC-45-01~11, DOC-14-01~04" },
          { id: "DS-SAPA-9", label: "SAPA 시행령 제4·5조 9대 의무이행 항목", note: "증빙+점검일 기반 자동 판정" },
        ],
        setup: "시드 기준 OVERDUE 2건, DUE_SOON/신규 알림 대상 6건, SAPA 증빙 누락 2건(SAPA-4-4, SAPA-4-8).",
        steps: [
          "1) POST /api/v1/ehs/compliance/daily-check 를 1차 호출한다.",
          "2) 같은 날 2차 호출해 중복 알림이 0건인지 확인한다.",
          "3) SAPA 패널에서 누락 항목에 증빙 문서를 등록해 COMPLIANT 전환을 확인한다.",
        ],
        result: "1차 점검 checked=15 / overdue=2 / notified=6 (Outbox 6건 적재), 2차 점검 notified=0.",
        meaning: "notified_stage 단계당 1회 제한으로 알림 피로도를 방지하고, 증빙 없는 항목은 미이행으로 투명하게 표시한다.",
        decision: "지연(OVERDUE) 서류는 완료 처리(정책 B)하고, 법령 개정(LAW_CHANGED)은 별도 사유를 입력해 확인 해제한다.",
        tips: ["ISO 조항 [검증] 표시 15건은 법령 원문 대조 후 verify API로 확정 해제한다."],
      },
      {
        id: "PB-03",
        question: "배터리 에이징 룸 온도 센서가 MQTT로 73.4℃를 보내면 경보가 어떻게 전파되는가?",
        path: [
          { label: "EHS 홈", to: "/" },
          { label: "현장 관제·점검", to: "/monitoring" },
        ],
        datasets: [
          { id: "DS-MQTT-01", label: "토픽 ehs/P01/BAT-AGE-01/temperature_c", note: "임계치 warn=50 / critical=65℃" },
        ],
        setup: "ax-mqtt(:1883) 기동, ax-ehs-ingest(:4151) mqttConfigured=true 상태.",
        steps: [
          "1) mosquitto_pub으로 {\"value\":73.4} 페이로드를 발행한다.",
          "2) ehs.safety_alerts 및 ehs.outbox_events 적재를 확인한다.",
          "3) /monitoring 화면에서 경보 Ack → Resolve 후 비상대응 훈련을 기록한다.",
        ],
        result: "severity=CRITICAL, status=OPEN 경보 1건 및 com.ax.ehs.safety-alert.triggered.v1 Outbox 1건 자동 생성.",
        meaning: "IoT 수집(ax-ehs-ingest)과 웹 결재(ax-ehs-api)가 분리되어 대량 센서 유입 시에도 관리 화면이 영향받지 않는다.",
        decision: "CRITICAL 경보 발생 시 즉시 설비 담당자가 Ack하고 비상대응 매뉴얼에 따라 조치 결과를 남긴다.",
        tips: ["JSON 외에 단순 숫자 문자열(예 73.4) 페이로드도 자동 파싱된다."],
      },
      {
        id: "PB-04",
        question: "현장 용기에 부착한 MSDS QR 라벨이 분실·유출되면 어떻게 즉시 차단하는가?",
        path: [
          { label: "화학물질·SDS", to: "/chemicals" },
          { label: "QR 공개 MSDS", to: "/msds-view" },
        ],
        datasets: [
          { id: "DS-CHEM-01", label: "P02 염화제2철 에칭액 (CAS 7705-08-0)", note: "qr_token 자동 발급" },
        ],
        setup: "화학물질 상세 패널에서 기존 QR 토큰 URL로 /msds-view가 열리는 상태를 확인한다.",
        steps: [
          "1) 화학물질 상세 패널의 QR 재발급 버튼을 클릭한다.",
          "2) 이전 QR 토큰으로 /api/v1/public/msds/:old_token 호출 시 HTTP 404를 확인한다.",
          "3) 새 토큰으로 라벨을 재인쇄해 부착한다.",
        ],
        result: "신규 qr_token 발급 및 감사 로그(ROTATE_QR_TOKEN) 기록, 구 토큰 즉시 만료(404).",
        meaning: "내부 UUID와 공개 QR 토큰을 분리해 라벨 유출 시에도 마스터 데이터 노출 없이 차단할 수 있다.",
        decision: "분실·훼손 확인 즉시 재발급하고 현장 비치본 MSDS 원문 상태를 함께 점검한다.",
        tips: ["QR 공개 응답에는 사번·이메일·내부 사용자 ID가 절대 포함되지 않는다."],
      },
      {
        id: "PB-05",
        question: "글로벌 고객사 감사 요청 시 LTIR/TRIR 안전지표와 RoHS/REACH 준수율을 어떻게 추출하는가?",
        path: [
          { label: "사고·CAPA", to: "/incidents" },
          { label: "환경·ESG", to: "/environment" },
        ],
        datasets: [
          { id: "DS-ESG-01", label: "OSHA 200,000h 기준 안전지표 & 화학물질 감사 요약", note: "UTF-8 BOM CSV 지원" },
        ],
        setup: "사고 5-Why 원인조사 및 화학물질 RoHS/REACH 플래그가 입력된 상태.",
        steps: [
          "1) /incidents 하단 바에서 TRIR·LTIR·아차사고 건수를 확인한다.",
          "2) /environment 하단 바에서 RoHS 적합률·REACH SVHC·ISO 서류 준수율을 확인한다.",
          "3) 각 탭의 CSV 내보내기로 Excel 호환(UTF-8 BOM) 파일을 제출한다.",
        ],
        result: "compute_incident_rate(2, 500000) = 0.80 등 OSHA 표준 공식으로 서버에서 실시간 산출.",
        meaning: "VelocityEHS·SpheraCloud 수준의 글로벌 고객사 감사 증적을 단일 DB에서 즉시 추출한다.",
        decision: "REACH SVHC 물질이 포함되거나 RoHS 부적합 시 PLM/WMS/QMS 연계 Outbox 경보를 확인한다.",
        tips: ["exposureHours 쿼리 파라미터로 사업장 실측 근로시간을 지정해 정밀 산출할 수 있다."],
      },
    ],
  },
];
