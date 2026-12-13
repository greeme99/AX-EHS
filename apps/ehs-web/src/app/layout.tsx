// AX-EHS 루트 레이아웃으로 STD-UI-07 공통 스크립트(ax-common.js)와 3단 셸을 연결한다.

import type { Metadata } from "next";
import Script from "next/script";
import "./globals.css";
import { EhsShell } from "@/components/EhsShell";

export const metadata: Metadata = {
  title: "AX-EHS | 스마트 환경·보건·안전 통합 시스템",
  description: "Enterprise Digital OS - AX-EHS",
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html lang="ko">
      <body>
        <Script
          src="http://localhost:3010/ax-common.js"
          strategy="afterInteractive"
        />
        <EhsShell>{children}</EhsShell>
      </body>
    </html>
  );
}
