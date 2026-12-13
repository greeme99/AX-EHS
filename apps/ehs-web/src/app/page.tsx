// AX-EHS 홈 대시보드 P0 골격 화면을 렌더링한다.

const KPI_CARDS = [
  { title: "운영 사업장", value: "7개소", sub: "국내 3 · 해외 4 (AX)" },
  { title: "진행 중 위험성평가", value: "0건", sub: "P1 연동 예정" },
  { title: "활성 고위험 작업허가(PTW)", value: "0건", sub: "P2 연동 예정" },
  { title: "실시간 IoT 경보", value: "정상", sub: "배터리·클린룸 P3 예정" },
];

export default function EhsHomePage() {
  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-xl font-bold">AX-EHS 통합 현황판</h1>
        <p className="text-sm opacity-75 mt-1">
          국내외 7개 제조사업장(배터리/ESS · 의료기기/FPCB · 수처리 필터) 환경·보건·안전 통합 관제
        </p>
      </div>

      <section className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4">
        {KPI_CARDS.map((card) => (
          <div
            key={card.title}
            className="p-4 rounded-lg border border-[var(--ax-border)] bg-[var(--ax-surface)]"
          >
            <div className="text-xs font-semibold opacity-70">{card.title}</div>
            <div className="text-2xl font-bold mt-2">{card.value}</div>
            <div className="text-xs opacity-60 mt-1">{card.sub}</div>
          </div>
        ))}
      </section>
    </div>
  );
}
