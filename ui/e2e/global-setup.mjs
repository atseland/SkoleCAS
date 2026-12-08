// Felles oppsett for `pnpm e2e` og `pnpm e2e:files` (`--test-global-setup`): testserveren bygges én
// gang per kjøring, ikke én gang per fil (3 s per fil selv uten endringer, målt 2026-12-08).
// Testfilene kjøres i egne prosesser og arver miljøet.
import { buildServer } from "./harness.mjs";

/** Hvor mange testfiler som kjøres samtidig. Hver fil har egen server, port og nettleser. */
export const CONCURRENCY = Number(process.env.E2E_CONCURRENCY ?? 5);

export function globalSetup() {
  process.env.E2E_SERVER_BIN ||= buildServer();
}
