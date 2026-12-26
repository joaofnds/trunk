import { type Audit, audit, type Section } from "./audit.js";
import { Palette } from "./palette.js";

const PALETTE = new Palette(`
	--black: oklch(0 0 0);
	--white: oklch(1 0 0);
	--gray: oklch(0.56 0 0);
	--opacity-dimmed: 0.5;
`);

export function auditChip(...checks: Section["checks"]): Audit {
	return audit([{ title: "Chip", checks }], PALETTE);
}
