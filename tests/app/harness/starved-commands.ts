const STALL_MS = Number(process.env.TRUNK_HOST_STALL_MS ?? "0");
const STALL_CMD = process.env.TRUNK_HOST_STALL_CMD ?? "";

export function isStarved(cmd: string): boolean {
	return STALL_MS > 0 && cmd.includes(STALL_CMD);
}

export function starve(): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, STALL_MS));
}
