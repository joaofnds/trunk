export function pathYs(path: string): number[] {
	const tokens = path.split(" ");
	const ys: number[] = [];
	let at = 0;
	while (at < tokens.length) {
		const command = tokens[at++];
		if (command === "M") {
			at++;
			ys.push(Number(tokens[at++]));
		} else if (command === "V") {
			ys.push(Number(tokens[at++]));
		} else if (command === "C") {
			for (let point = 0; point < 3; point++) {
				at++;
				ys.push(Number(tokens[at++]));
			}
		} else if (command === "H") {
			at++;
		} else {
			throw new Error(`unexpected path command: ${command}`);
		}
	}

	return ys;
}

export function dashSpans(
	path: string,
	centreX: number,
	centreY: number,
	radius: number,
): [number, number][] {
	const along = (x: number, y: number) => {
		const angle = Math.atan2(y - centreY, x - centreX);
		const turn = angle < -1e-9 ? angle + 2 * Math.PI : Math.max(angle, 0);

		return Math.round(turn * radius * 100) / 100;
	};

	return path
		.split("M ")
		.filter((subpath) => subpath !== "")
		.map((subpath) => {
			const [x0, y0, command, radiusX, ry, , largeArc, sweep, x1, y1] = subpath
				.trim()
				.split(" ");
			if (
				command !== "A" ||
				Number(radiusX) !== radius ||
				Number(ry) !== radius
			) {
				throw new Error(`not an arc of the ring: M ${subpath}`);
			}

			if (largeArc !== "0") throw new Error(`not the short arc: M ${subpath}`);

			if (sweep !== "1") throw new Error(`not clockwise: M ${subpath}`);

			return [along(Number(x0), Number(y0)), along(Number(x1), Number(y1))] as [
				number,
				number,
			];
		})
		.sort(([a], [b]) => a - b);
}
