import { buildOffsets } from "../../lib/virtual-window.js";

export const uniformOffsets = (count: number, height: number) =>
	buildOffsets(new Array(count).fill(height));
