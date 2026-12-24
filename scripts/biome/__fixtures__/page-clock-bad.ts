export function readsTheClock(remind: () => void): readonly unknown[] {
	return [
		setTimeout(remind, 100),
		window.setTimeout(remind, 100),
		globalThis.setInterval(remind, 100),
		clearTimeout(1),
		window.clearInterval(1),
		requestAnimationFrame(remind),
		window.cancelAnimationFrame(1),
		performance.now(),
		Date.now(),
		new Date(),
		{ now: Date.now },
	];
}
