/**
 * Starves a chosen host command, so a wait that only fails on a loaded machine
 * can be made to fail on demand. Seeing a test fail for the reason claimed is
 * the only thing that makes a fix for it trustworthy, without loading the whole
 * machine.
 *
 * `TRUNK_HOST_STALL_MS` sets the delay; `TRUNK_HOST_STALL_CMD` narrows it to the
 * commands whose name contains that substring, defaulting to all of them. Both
 * are unset in the gate. A stall is paid per command, so a wait costing several
 * round trips pays it several times over.
 */
const STALL_MS = Number(process.env.TRUNK_HOST_STALL_MS ?? "0");
const STALL_CMD = process.env.TRUNK_HOST_STALL_CMD ?? "";

export function isStarved(cmd: string): boolean {
	return STALL_MS > 0 && cmd.includes(STALL_CMD);
}

export function starve(): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, STALL_MS));
}
