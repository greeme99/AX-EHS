// AX-EHS Next.js 설정 (운영 경량화를 위해 standalone 출력 활성화).

import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  output: "standalone",
};

export default nextConfig;
