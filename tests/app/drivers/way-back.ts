/** The keys and the mouse buttons that go back to what the reader left, and
 *  forward again. */
export class WayBackDriver {
	/** Presses the key that goes back, with the focus on nothing. */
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

	/** Presses the mouse's back button over the window. */
	pressMouseBack(): void {
		this.releaseMouse(3);
	}

	/** Presses the mouse's forward button over the window. */
	pressMouseForward(): void {
		this.releaseMouse(4);
	}

	private releaseMouse(button: number): void {
		document.body.dispatchEvent(
			new MouseEvent("mouseup", { button, bubbles: true, cancelable: true }),
		);
	}
}
