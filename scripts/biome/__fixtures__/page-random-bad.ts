export function drawsAtRandom(): readonly unknown[] {
	return [
		Math.random(),
		{ random: Math.random },
		crypto.randomUUID(),
		crypto.getRandomValues(new Uint8Array(8)),
	];
}
