export class WayBackDriver {
	pressBackKey(): void {
		const mac = navigator.platform.startsWith("Mac");
		document.body.dispatchEvent(
			new KeyboardEvent("keydown", {
				key: mac ? "[" : "ArrowLeft",
				metaKey: mac,
				altKey: !mac,
				bubbles: true,
				cancelable: true,
			}),
		);
	}

	pressMouseBack(): void {
		this.releaseMouse(3);
	}

	pressMouseForward(): void {
		this.releaseMouse(4);
	}

	private releaseMouse(button: number): void {
		document.body.dispatchEvent(
			new MouseEvent("mouseup", { button, bubbles: true, cancelable: true }),
		);
	}
}
