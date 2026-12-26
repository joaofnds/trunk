import { describe, expect, it } from "vitest";
import {
	dragTo,
	grabAt,
	letGo,
	sidebarAt,
} from "../../__tests__/helpers/repo/sized-sidebar.js";
import { PaneSizing } from "./pane-sizing.js";

describe(PaneSizing, () => {
	it("collapses on a step below its floor", () => {
		const { pane, sizing } = sidebarAt(88);

		sizing.step(-8);
		sizing.step(-8);

		expect(pane).toEqual({ width: 88, collapsed: true });
	});

	it("opens a collapsed pane at its floor on a widening step", () => {
		const { pane, sizing } = sidebarAt(300, { collapsed: true });

		sizing.step(8);

		expect(pane).toEqual({ width: 80, collapsed: false });
	});

	it("collapses on a drag below its floor", () => {
		const { pane, sizing } = sidebarAt(200);

		sizing.startResize(grabAt(1000));
		dragTo(879);

		expect(pane.collapsed).toBe(true);
	});

	it("reopens at the width the last run of narrowing steps began at", () => {
		const { pane, sizing } = sidebarAt(90);

		for (const delta of [-8, 8, 8, -8, -8, -8]) sizing.step(delta);

		expect(pane).toEqual({ width: 98, collapsed: true });
	});

	it("starts a new run of narrowing steps after a drag", () => {
		const { pane, sizing } = sidebarAt(200);

		sizing.step(-8);
		sizing.startResize(grabAt(1000));
		dragTo(898);
		letGo();
		sizing.step(-8);
		sizing.step(-8);

		expect(pane).toEqual({ width: 90, collapsed: true });
	});

	it("closes on a toggle and reopens on the next at the width it had", () => {
		const { pane, collapses, sizing } = sidebarAt(200);

		sizing.toggle();
		sizing.toggle();

		expect(collapses).toEqual([true, false]);
		expect(pane).toEqual({ width: 200, collapsed: false });
	});

	it("stops following the pointer once the drag is released", () => {
		const { pane, stored, sizing } = sidebarAt(200);

		sizing.startResize(grabAt(1000));
		dragTo(1040);
		letGo();
		dragTo(1100);

		expect(pane).toEqual({ width: 240, collapsed: false });
		expect(stored).toEqual([240]);
	});

	it("stops a drag at the most the room beside it allows", () => {
		const { pane, sizing } = sidebarAt(200, { room: 260 });

		sizing.startResize(grabAt(1000));
		dragTo(1200);

		expect(pane.width).toBe(260);
	});

	it("keeps its floor when the room beside it allows less", () => {
		const { pane, sizing } = sidebarAt(200, { room: 50 });

		sizing.startResize(grabAt(1000));
		dragTo(1010);

		expect(pane).toEqual({ width: 80, collapsed: false });
	});

	it("starts a drag from the width the layout draws it at", () => {
		const { pane, sizing } = sidebarAt(200, { drawnUpTo: 150 });

		sizing.startResize(grabAt(1000));
		dragTo(1010);

		expect(pane.width).toBe(160);
	});

	it("steps from the width the layout draws it at", () => {
		const { pane, sizing } = sidebarAt(200, { drawnUpTo: 150 });

		sizing.step(-8);

		expect(pane.width).toBe(142);
	});

	it("keeps the width the user gave it through a press that moves nothing", () => {
		const { pane, stored, sizing } = sidebarAt(200, { drawnUpTo: 150 });

		sizing.startResize(grabAt(1000));
		letGo();

		expect(pane.width).toBe(200);
		expect(stored).toEqual([]);
	});

	it("reopens a pane a drag collapsed at the width the layout drew it at", () => {
		const { pane, stored, sizing } = sidebarAt(200, { drawnUpTo: 150 });

		sizing.startResize(grabAt(1000));
		dragTo(800);
		letGo();

		expect(pane).toEqual({ width: 150, collapsed: true });
		expect(stored).toEqual([150]);
	});

	it("stores the width a step leaves it at", () => {
		const { stored, sizing } = sidebarAt(200);

		sizing.step(-8);

		expect(stored).toEqual([192]);
	});

	it("stores the width it reopens at when a step closes it", () => {
		const { stored, sizing } = sidebarAt(88);

		sizing.step(-8);
		sizing.step(-8);

		expect(stored).toEqual([80, 88]);
	});

	it("stores nothing for a drag that closes it at the width it began at", () => {
		const { pane, stored, sizing } = sidebarAt(200);

		sizing.startResize(grabAt(1000));
		dragTo(879);
		letGo();

		expect(pane).toEqual({ width: 200, collapsed: true });
		expect(stored).toEqual([]);
	});

	it("reports the pane collapsed or opened only when it changes", () => {
		const { collapses, sizing } = sidebarAt(200);

		sizing.startResize(grabAt(1000));
		dragTo(1010);
		dragTo(1020);
		dragTo(879);
		dragTo(890);
		letGo();

		expect(collapses).toEqual([true, false]);
	});

	it("stores nothing for a step that leaves its width as it was", () => {
		const { stored, sizing } = sidebarAt(600);

		sizing.step(8);

		expect(stored).toEqual([]);
	});

	it("stores nothing for a drag that ends where it began", () => {
		const { stored, sizing } = sidebarAt(200);

		sizing.startResize(grabAt(1000));
		dragTo(1040);
		dragTo(1000);
		letGo();

		expect(stored).toEqual([]);
	});

	it("stores nothing for a drag that narrows it and then closes it", () => {
		const { pane, stored, sizing } = sidebarAt(200);

		sizing.startResize(grabAt(1000));
		dragTo(950);
		dragTo(800);
		letGo();

		expect(pane).toEqual({ width: 200, collapsed: true });
		expect(stored).toEqual([]);
	});

	describe("when the layout draws it narrower than its width", () => {
		it("stores once the width a step leaves it at", () => {
			const { stored, sizing } = sidebarAt(200, { drawnUpTo: 150 });

			sizing.step(-8);

			expect(stored).toEqual([142]);
		});

		it("stores once the width a drag leaves it at", () => {
			const { stored, sizing } = sidebarAt(200, { drawnUpTo: 150 });

			sizing.startResize(grabAt(1000));
			dragTo(1010);
			dragTo(1020);
			letGo();

			expect(stored).toEqual([170]);
		});

		it("stores once the drawn width it reopens at when a step closes it", () => {
			const { pane, stored, sizing } = sidebarAt(200, { drawnUpTo: 85 });

			sizing.step(-8);

			expect(pane).toEqual({ width: 85, collapsed: true });
			expect(stored).toEqual([85]);
		});
	});
});
