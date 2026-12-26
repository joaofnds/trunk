import type { TabStripDriver } from "./tab-strip-driver.js";

export async function toggleWithMotion(
	strip: TabStripDriver,
	{
		prepare,
		members,
		motion,
	}: {
		prepare: (strip: TabStripDriver) => Promise<void>;
		members: readonly string[];
		motion: "reduce" | "no-preference";
	},
) {
	await strip.tab("after").click();
	await prepare(strip);
	await strip.useMotion(motion);

	return strip.measureToggle(strip.slot("after"), members.length);
}

export async function toggleInWindow(
	strip: TabStripDriver,
	{ members, width }: { members: readonly string[]; width: number },
) {
	await strip.resizeWindow(width);
	await strip.useMotion("no-preference");

	return strip.measureToggle(strip.slot("after"), members.length);
}

export async function toggleCrowded(
	strip: TabStripDriver,
	members: readonly string[],
) {
	await strip.useMotion("no-preference");
	await strip.resizeStrip(680);

	return strip.measureToggle(strip.slot("after"), members.length);
}
