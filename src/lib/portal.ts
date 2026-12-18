/** Moves the element to <body> so ancestors with `zoom`/`transform` cannot shift fixed positioning. */
export function portal(node: HTMLElement) {
	document.body.appendChild(node);
	return {
		destroy() {
			node.remove();
		},
	};
}
