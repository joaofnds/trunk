/** Where a token stands in a row of 18px lines that starts 50px down the page. */
export function textBox(left: number, right: number, line = 0) {
	return { left, right, top: 52 + line * 18, height: 14 };
}
