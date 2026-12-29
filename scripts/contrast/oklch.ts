/** Color math as CSS Color 4 and WCAG 2 define it. */
export interface Oklch {
	readonly lightness: number;
	readonly chroma: number;
	/** In degrees. */
	readonly hue: number;
	readonly alpha: number;
}

/** Gamma-encoded, each channel from 0 to 1. */
export type Rgb = readonly [red: number, green: number, blue: number];

export function faded(color: Oklch, share: number): Oklch {
	return { ...color, alpha: color.alpha * share };
}

export function mixed(first: Oklch, second: Oklch, firstShare: number): Oklch {
	const secondShare = 1 - firstShare;
	const between = (from: number, to: number) =>
		from * firstShare + to * secondShare;
	const turn = ((second.hue - first.hue + 540) % 360) - 180;

	return {
		lightness: between(first.lightness, second.lightness),
		chroma: between(first.chroma, second.chroma),
		hue: (first.hue + turn * secondShare + 360) % 360,
		alpha: 1,
	};
}

export function srgbOf(color: Oklch): Rgb {
	const [red, green, blue] = linearSrgbOf(color);

	return [painted(red), painted(green), painted(blue)];
}

export function over(top: Oklch, below: Rgb): Rgb {
	const [red, green, blue] = srgbOf(top);
	const covered = (paint: number, under: number) =>
		paint * top.alpha + under * (1 - top.alpha);

	return [
		covered(red, below[0]),
		covered(green, below[1]),
		covered(blue, below[2]),
	];
}

export function contrastRatio(one: Rgb, other: Rgb): number {
	const luminances = [luminanceOf(one), luminanceOf(other)];

	return (Math.max(...luminances) + 0.05) / (Math.min(...luminances) + 0.05);
}

function linearSrgbOf({ lightness, chroma, hue }: Oklch): Rgb {
	const radians = (hue * Math.PI) / 180;
	const greenRed = chroma * Math.cos(radians);
	const blueYellow = chroma * Math.sin(radians);

	const long =
		(lightness + 0.3963377774 * greenRed + 0.2158037573 * blueYellow) ** 3;
	const medium =
		(lightness - 0.1055613458 * greenRed - 0.0638541728 * blueYellow) ** 3;
	const short =
		(lightness - 0.0894841775 * greenRed - 1.291485548 * blueYellow) ** 3;

	return [
		4.0767416621 * long - 3.3077115913 * medium + 0.2309699292 * short,
		-1.2684380046 * long + 2.6097574011 * medium - 0.3413193965 * short,
		-0.0041960863 * long - 0.7034186147 * medium + 1.707614701 * short,
	];
}

/** A channel's linear intensity as the screen gets it, in one of 256 steps. */
function painted(intensity: number): number {
	const held = Math.min(Math.max(intensity, 0), 1);
	const encoded =
		held <= 0.0031308 ? 12.92 * held : 1.055 * held ** (1 / 2.4) - 0.055;

	return Math.round(encoded * 255) / 255;
}

function luminanceOf([red, green, blue]: Rgb): number {
	return 0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue);
}

function linear(channel: number): number {
	return channel <= 0.04045
		? channel / 12.92
		: ((channel + 0.055) / 1.055) ** 2.4;
}
