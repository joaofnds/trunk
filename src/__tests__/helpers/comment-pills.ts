const TONE = /--color-thread-([a-z]+)/;

/** The comment counts drawn under `within`, each with the thread state whose
 *  color it takes, as `2 open`. */
export function commentPills(within: ParentNode): string[] {
	return Array.from(
		within.querySelectorAll<HTMLElement>(".comment-badge-pill"),
		(pill) => {
			const tone = pill.style.getPropertyValue("--thread-tone");
			return `${pill.textContent?.trim()} ${TONE.exec(tone)?.[1]}`;
		},
	);
}
