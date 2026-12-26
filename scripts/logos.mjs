// Regenerates src/logos.json: one-colour provider logos, drawn as halftone dots by the app.
// Lobe Icons (MIT) and Simple Icons (CC0). The logos belong to their companies.
// usage: node scripts/logos.mjs
import fs from 'node:fs'

const LOBE = 'https://cdn.jsdelivr.net/npm/@lobehub/icons-static-svg@1.107.0/icons/'
const SIMPLE = 'https://cdn.jsdelivr.net/npm/simple-icons@16.41.0/icons/'
/** Logo: the omp providers that carry it. An id also stands for what follows it with a dash, as in kimi-code. */
const WHO = {
	google: 'google', openai: 'openai', anthropic: 'anthropic', zai: 'zai', zhipu: 'zhipu', kimi: 'kimi', moonshot: 'moonshot', openrouter: 'openrouter', githubcopilot: 'github-copilot', cursor: 'cursor', devin: 'devin', antigravity: 'antigravity',
	xai: 'xai', kiro: 'kiro', alibabacloud: 'alibaba', qwen: 'qwen', sakana: 'sakana', sambanova: 'sambanova', minimax: 'minimax', xiaomimimo: 'xiaomi', fireworks: 'fireworks firepass', cline: 'cline', commandcode: 'commandcode', deepseek: 'deepseek', stepfun: 'stepfun',
	muse: 'muse', meta: 'meta', inception: 'inception', cerebras: 'cerebras', chutes: 'chutes', baseten: 'baseten', together: 'together', nvidia: 'nvidia', novita: 'novita', deepinfra: 'deepinfra', huggingface: 'huggingface', perplexity: 'perplexity',
	baiducloud: 'qianfan', venice: 'venice', siliconcloud: 'siliconflow', wafer: 'wafer', vercel: 'vercel', cloudflare: 'cloudflare', snowflake: 'snowflake', kilocode: 'kilo', zenmux: 'zenmux', opencode: 'opencode', tavily: 'tavily', kagi: 'kagi', exa: 'exa',
	typesafeai: 'typesafe', liquid: 'liquid', ollama: 'ollama', lmstudio: 'lm-studio', vllm: 'vllm', gmicloud: 'gmi-cloud', mistral: 'mistral', groq: 'groq', bedrock: 'amazon-bedrock', azure: 'azure', vertexai: 'google-vertex',
	'simple:gitlab': 'gitlab', 'simple:scaleway': 'scaleway', 'simple:modal': 'modal',
}
const out = {}
await Promise.all(Object.entries(WHO).map(async ([logo, id]) => {
	const r = await fetch(logo.startsWith('simple:') ? `${SIMPLE}${logo.slice(7)}.svg` : `${LOBE}${logo}.svg`)
	const svg = r.ok && (await r.text())
	// Shapes only: nothing else of a downloaded file reaches the app.
	const shapes = svg && [...svg.matchAll(/<path\b[^>]*?\sd="([MmLlHhVvCcSsQqTtAaZz\d\s.,eE+-]+)"[^>]*>/g)].map(m => [m[1], /evenodd/.test(m[0]) || /fill-rule="evenodd"/.test(svg)])
	const box = svg && svg.match(/viewBox="([\d.\s-]+)"/)?.[1]
	if (!shapes?.length || box !== '0 0 24 24') return console.log('left out', logo, r.status, box, shapes?.length)
	for (const one of id.split(' ')) out[one] = shapes.map(([d, even]) => `<path d="${d}"${even ? ' fill-rule="evenodd"' : ''}/>`).join('')
}))
fs.writeFileSync('src/logos.json', JSON.stringify(Object.fromEntries(Object.entries(out).sort())))
console.log(Object.keys(out).length, 'logos')
