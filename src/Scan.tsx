import decode from 'qr/decode.js'
import { onCleanup, onMount } from 'solid-js'

/** The camera, until `take` accepts a code. Pictures are read here and go nowhere. */
export default function Scan(p: { take: (text: string) => boolean; onClose: (why?: string) => void }) {
	let video!: HTMLVideoElement
	let camera: MediaStream | undefined
	let gone = false
	const hidden = () => document.hidden && p.onClose()
	onMount(async () => {
		document.addEventListener('visibilitychange', hidden)
		try {
			camera = await navigator.mediaDevices.getUserMedia({ video: { facingMode: 'environment', width: { ideal: 1280 }, height: { ideal: 1280 } } })
		} catch (e: any) {
			return gone || p.onClose(e?.name === 'NotAllowedError' ? 'The camera is not allowed. Allow it for omp in your phone’s settings, or paste the link.' : 'No camera could be opened. Paste the link instead.')
		}
		if (gone) return camera.getTracks().forEach(t => t.stop())
		video.srcObject = camera
		await video.play().catch(() => {})
		const paper = document.createElement('canvas').getContext('2d', { willReadFrequently: true })!
		while (!gone) {
			// The square on screen is the middle of the picture; that is also what is read.
			const side = Math.min(video.videoWidth, video.videoHeight)
			if (side) {
				const size = (paper.canvas.width = paper.canvas.height = Math.min(side, 640))
				paper.drawImage(video, (video.videoWidth - side) / 2, (video.videoHeight - side) / 2, side, side, 0, 0, size, size)
				let text = ''
				try {
					text = decode(paper.getImageData(0, 0, size, size))
				} catch {} // No code in this picture.
				if (text && p.take(text)) return
			}
			await new Promise(r => setTimeout(r, 120))
		}
	})
	onCleanup(() => {
		gone = true
		document.removeEventListener('visibilitychange', hidden)
		camera?.getTracks().forEach(t => t.stop())
	})
	return (
		<div class="scan">
			<video ref={video} muted playsinline aria-label="Camera" />
			<i aria-hidden="true" />
		</div>
	)
}
