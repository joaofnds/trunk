import type { ScrollAxisExtent } from "../../../lib/scroll/scroll-axis.js";
import type { Pan } from "../../../lib/scroll/scroll-pan.js";

export class FakePan implements Pan {
	offset = 0;

	private readonly band = { start: 50, length: 100, range: 300 };

	extent(pane: HTMLElement): ScrollAxisExtent {
		return {
			trackStart: this.band.start - pane.scrollLeft,
			trackLength: this.band.length,
			offset: this.offset,
			scrollLength: this.band.length + this.band.range,
			clientLength: this.band.length,
		};
	}

	scrollTo(offset: number) {
		this.offset = offset;
	}
}
