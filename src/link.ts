// Client half of src-tauri/src/link.rs: a sealed WebSocket with requests, replies and events.
import nacl from 'tweetnacl'

/** `me` is the name this phone was given its own key under; without it the key is the one from the pairing link. */
export type Endpoint = { url: string; key: string; me?: string }
export type LinkState = 'connecting' | 'open' | 'lost' | 'refused'

const bytes = (b64: string) => Uint8Array.from(atob(b64.replace(/-/g, '+').replace(/_/g, '/')), c => c.charCodeAt(0))
const base64 = (b: Uint8Array) => btoa(String.fromCharCode(...b))
const utf8 = new TextEncoder()
const text = new TextDecoder()

function nonce(direction: number, counter: number) {
	const n = new Uint8Array(24)
	n[0] = direction
	new DataView(n.buffer).setBigUint64(16, BigInt(counter))
	return n
}

export class Link {
	#ws?: WebSocket
	#next = 1
	#waiting = new Map<number, { ok: (v: any) => void; fail: (e: Error) => void }>()
	#send?: (v: unknown) => void
	#retry = 0
	#stopped = false
	#nap?: ReturnType<typeof setTimeout>

	constructor(
		readonly to: Endpoint,
		readonly on: { state: (s: LinkState) => void; event: (e: any) => void },
		/** Lets go while nobody looks, for an app that hears what matters in another way. */
		readonly rests = () => false,
	) {
		this.#connect()
		// A phone coming back from sleep holds a dead socket; try again at once.
		document.addEventListener('visibilitychange', () => {
			if (document.hidden) this.#rest()
			else if (!this.#stopped && this.#ws?.readyState !== WebSocket.OPEN) this.#connect()
		})
	}

	#rest() {
		clearTimeout(this.#nap)
		this.#nap = setTimeout(() => {
			if (!document.hidden || this.#stopped || !this.rests()) return
			if (this.#waiting.size) return this.#rest() // a download, or an answer on its way
			const ws = this.#ws
			this.#ws = this.#send = undefined
			ws?.close()
			this.on.state('lost')
		}, 20000)
	}

	#connect() {
		this.#ws?.close()
		this.on.state('connecting')
		const ws = (this.#ws = new WebSocket(this.to.url))
		ws.binaryType = 'arraybuffer'
		const mine = nacl.randomBytes(16)
		let key: Uint8Array | undefined
		let sent = 0
		let received = 0
		ws.onopen = () => ws.send(base64(mine) + (this.to.me ? ` ${this.to.me}` : ''))
		ws.onmessage = ({ data }) => {
			if (ws !== this.#ws) return
			if (!key) {
				key = nacl.hash(new Uint8Array([...bytes(this.to.key), ...mine, ...bytes(data)])).slice(0, 32)
				this.#send = v => ws.send(nacl.secretbox(utf8.encode(JSON.stringify(v)), nonce(2, sent++), key!) as BufferSource)
				this.on.state('open')
				return
			}
			const plain = nacl.secretbox.open(new Uint8Array(data), nonce(1, received++), key)
			if (!plain) return ws.close()
			this.#retry = 0
			const msg = JSON.parse(text.decode(plain))
			if (!('re' in msg)) return this.on.event(msg)
			const w = this.#waiting.get(msg.re)
			this.#waiting.delete(msg.re)
			if ('error' in msg) w?.fail(new Error(msg.error))
			else w?.ok(msg.data)
		}
		ws.onclose = () => {
			if (ws !== this.#ws || this.#stopped) return
			this.#send = undefined
			for (const w of this.#waiting.values()) w.fail(new Error('Connection lost'))
			this.#waiting.clear()
			// The host hangs up right after the handshake when the key is wrong.
			const refused = key && received === 0 && this.#retry > 1
			this.on.state(refused ? 'refused' : 'lost')
			setTimeout(() => ws === this.#ws && this.#connect(), Math.min(500 * 2 ** this.#retry++, 8000))
		}
	}

	request<T = any>(op: string, args: { id?: never; op?: never; [k: string]: unknown } = {}): Promise<T> {
		return new Promise((ok, fail) => {
			if (!this.#send) return fail(new Error('Not connected'))
			const id = this.#next++
			this.#waiting.set(id, { ok, fail })
			this.#send({ id, op, ...args })
		})
	}

	stop() {
		this.#stopped = true
		this.#ws?.close()
	}
}
