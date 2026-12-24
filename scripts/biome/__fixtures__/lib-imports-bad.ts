import type { repoPanels } from "../../../src/components/repo/repo-panels.js";
import type StagingPanel from "../../../src/components/staging/StagingPanel.svelte";

export { repoPanels as panels } from "../../../src/components/repo/repo-panels.js";

export const load = () =>
	import("../../../src/components/commit/CommitDetail.svelte");
export type Panel = typeof StagingPanel | typeof repoPanels;
