// The original drawing of the mouse from above (not a photo or a render of a
// real product). The page shows it three times: in the hero, beside the app
// profiles and in the haptics card. Each copy needs its own ids, so `p` is a
// prefix for the gradients, filters and clip paths.

const RIPPLE = '<g class="g-ripples" transform="rotate(-24 72 424)"><ellipse cx="72" cy="424" rx="17" ry="27" fill="none" stroke="#FF5A1F" stroke-width="1.5" class="g-ripple"></ellipse><ellipse cx="72" cy="424" rx="17" ry="27" fill="none" stroke="#FF5A1F" stroke-width="1" class="g-ripple g-ripple-2"></ellipse></g>';

/** The drawing's inner SVG, in a 400 by 540 box. The hero copy has the
 * moving wheel ribs and the ripple around the thumb pad. */
export function mouseSvg(p: string, hero = false): string {
  return `<defs>
<radialGradient id="${p}-top" cx="270" cy="180" r="340" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#FFFFFF"></stop><stop offset=".42" stop-color="#F4F4F5"></stop><stop offset=".8" stop-color="#E2E2E5"></stop><stop offset="1" stop-color="#CFCFD4"></stop></radialGradient>
<linearGradient id="${p}-thumb" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#E9E9EC"></stop><stop offset=".6" stop-color="#DCDCE0"></stop><stop offset="1" stop-color="#CBCBD0"></stop></linearGradient>
<linearGradient id="${p}-well" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#C2C2C7"></stop><stop offset=".5" stop-color="#D6D6DA"></stop><stop offset="1" stop-color="#E6E6E9"></stop></linearGradient>
<linearGradient id="${p}-metal" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#6E6E75"></stop><stop offset=".22" stop-color="#B9B9BF"></stop><stop offset=".46" stop-color="#F6F6F8"></stop><stop offset=".62" stop-color="#C4C4CA"></stop><stop offset="1" stop-color="#5E5E65"></stop></linearGradient>
<linearGradient id="${p}-metalv" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF" stop-opacity=".0"></stop><stop offset=".5" stop-color="#FFFFFF" stop-opacity=".0"></stop><stop offset="1" stop-color="#0B0B0C" stop-opacity=".25"></stop></linearGradient>
<linearGradient id="${p}-key" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FAFAFB"></stop><stop offset="1" stop-color="#DADADE"></stop></linearGradient>
<radialGradient id="${p}-pad" cx=".45" cy=".4" r=".6"><stop offset="0" stop-color="#F3F3F5"></stop><stop offset="1" stop-color="#DDDDE1"></stop></radialGradient>
<filter id="${p}-b2" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="2"></feGaussianBlur></filter>
<filter id="${p}-b6" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="6"></feGaussianBlur></filter>
<filter id="${p}-b12" x="-40%" y="-40%" width="180%" height="180%"><feGaussianBlur stdDeviation="12"></feGaussianBlur></filter>
<clipPath id="${p}-clip"><path d="M238,22C292,20 326,34 334,78C340,118 332,170 338,230C346,300 352,380 334,440C316,494 270,520 212,520C168,520 120,512 84,496C50,482 26,458 26,426C26,394 40,372 62,356C84,340 104,318 112,286C120,240 122,170 132,110C144,48 184,24 238,22Z"></path></clipPath>
<clipPath id="${p}-tclip"><path d="M112,286C104,318 84,340 62,356C40,372 26,394 26,426C26,458 50,482 84,496C110,508 130,514 150,516C166,420 152,320 112,286Z"></path></clipPath>
<clipPath id="${p}-wc"><rect x="225" y="78" width="26" height="88" rx="13"></rect></clipPath>
<clipPath id="${p}-sc"><rect x="112" y="214" width="15" height="54" rx="7.5"></rect></clipPath>
</defs><path d="M238,22C292,20 326,34 334,78C340,118 332,170 338,230C346,300 352,380 334,440C316,494 270,520 212,520C168,520 120,512 84,496C50,482 26,458 26,426C26,394 40,372 62,356C84,340 104,318 112,286C120,240 122,170 132,110C144,48 184,24 238,22Z" fill="#0B0B0C" opacity=".16" filter="url(#${p}-b12)" transform="translate(6 14)"></path>
<path d="M238,22C292,20 326,34 334,78C340,118 332,170 338,230C346,300 352,380 334,440C316,494 270,520 212,520C168,520 120,512 84,496C50,482 26,458 26,426C26,394 40,372 62,356C84,340 104,318 112,286C120,240 122,170 132,110C144,48 184,24 238,22Z" fill="#0B0B0C" opacity=".14" filter="url(#${p}-b2)" transform="translate(1 3)"></path>
<path d="M238,22C292,20 326,34 334,78C340,118 332,170 338,230C346,300 352,380 334,440C316,494 270,520 212,520C168,520 120,512 84,496C50,482 26,458 26,426C26,394 40,372 62,356C84,340 104,318 112,286C120,240 122,170 132,110C144,48 184,24 238,22Z" fill="url(#${p}-top)"></path>
<g clip-path="url(#${p}-clip)">
  <path d="M112,286C104,318 84,340 62,356C40,372 26,394 26,426C26,458 50,482 84,496C110,508 130,514 150,516C166,420 152,320 112,286Z" fill="url(#${p}-thumb)"></path>
  <g clip-path="url(#${p}-tclip)"><path d="M150,516C166,420 152,320 112,286" fill="none" stroke="#0B0B0C" stroke-opacity=".16" stroke-width="10" filter="url(#${p}-b6)"></path></g>
  <path d="M150,516C166,420 152,320 112,286" fill="none" stroke="#FFFFFF" stroke-opacity=".9" stroke-width="1.6" transform="translate(2 0)"></path>
  <path d="M150,516C166,420 152,320 112,286" fill="none" stroke="#0B0B0C" stroke-opacity=".10" stroke-width="1" vector-effect="non-scaling-stroke"></path>
  <path d="M238,22C292,20 326,34 334,78C340,118 332,170 338,230C346,300 352,380 334,440C316,494 270,520 212,520C168,520 120,512 84,496C50,482 26,458 26,426C26,394 40,372 62,356C84,340 104,318 112,286C120,240 122,170 132,110C144,48 184,24 238,22Z" fill="none" stroke="#0B0B0C" stroke-opacity=".30" stroke-width="26" filter="url(#${p}-b12)"></path>
  <ellipse cx="366" cy="330" rx="46" ry="230" fill="#0B0B0C" opacity=".08" filter="url(#${p}-b12)"></ellipse>
  <ellipse cx="248" cy="470" rx="150" ry="40" fill="#0B0B0C" opacity=".06" filter="url(#${p}-b12)"></ellipse>
  <ellipse cx="292" cy="150" rx="40" ry="110" fill="#FFFFFF" opacity=".75" filter="url(#${p}-b12)" transform="rotate(-6 292 150)"></ellipse>
  <ellipse cx="178" cy="110" rx="24" ry="64" fill="#FFFFFF" opacity=".55" filter="url(#${p}-b12)" transform="rotate(12 178 110)"></ellipse>
  <path d="M124,216C180,238 286,238 340,208" fill="none" stroke="#FFFFFF" stroke-opacity=".95" stroke-width="1.4"></path>
  <path d="M124,214C180,236 286,236 340,206" fill="none" stroke="#0B0B0C" stroke-opacity=".20" stroke-width="1" vector-effect="non-scaling-stroke"></path>
</g>
<path d="M238,26L238,70" fill="none" stroke="#0B0B0C" stroke-opacity=".22" stroke-width="1" vector-effect="non-scaling-stroke"></path>
<path d="M238,26L238,70" fill="none" stroke="#FFFFFF" stroke-opacity=".9" stroke-width="1.2" transform="translate(1.4 0)"></path>
<path d="M238,214L238,226" fill="none" stroke="#0B0B0C" stroke-opacity=".18" stroke-width="1" vector-effect="non-scaling-stroke"></path>
<rect x="217" y="70" width="42" height="104" rx="21" fill="url(#${p}-well)"></rect>
<rect x="217" y="70" width="42" height="104" rx="21" fill="none" stroke="#0B0B0C" stroke-opacity=".14" stroke-width="1" vector-effect="non-scaling-stroke"></rect>
<rect x="225" y="78" width="26" height="88" rx="13" fill="#0B0B0C" opacity=".22" filter="url(#${p}-b2)" transform="translate(0 3)"></rect>
<rect x="225" y="78" width="26" height="88" rx="13" fill="url(#${p}-metal)"></rect>
<g clip-path="url(#${p}-wc)"><g${hero ? ' class="g-ribs"' : ""} stroke="#0B0B0C" stroke-opacity=".28" stroke-width="1.1"><line x1="225" x2="251" y1="74" y2="74"></line><line x1="225" x2="251" y1="79" y2="79"></line><line x1="225" x2="251" y1="84" y2="84"></line><line x1="225" x2="251" y1="89" y2="89"></line><line x1="225" x2="251" y1="94" y2="94"></line><line x1="225" x2="251" y1="99" y2="99"></line><line x1="225" x2="251" y1="104" y2="104"></line><line x1="225" x2="251" y1="109" y2="109"></line><line x1="225" x2="251" y1="114" y2="114"></line><line x1="225" x2="251" y1="119" y2="119"></line><line x1="225" x2="251" y1="124" y2="124"></line><line x1="225" x2="251" y1="129" y2="129"></line><line x1="225" x2="251" y1="134" y2="134"></line><line x1="225" x2="251" y1="139" y2="139"></line><line x1="225" x2="251" y1="144" y2="144"></line><line x1="225" x2="251" y1="149" y2="149"></line><line x1="225" x2="251" y1="154" y2="154"></line><line x1="225" x2="251" y1="159" y2="159"></line><line x1="225" x2="251" y1="164" y2="164"></line><line x1="225" x2="251" y1="169" y2="169"></line></g></g>
<rect x="225" y="78" width="26" height="88" rx="13" fill="url(#${p}-metalv)"></rect>
<rect x="229" y="190" width="18" height="22" rx="6.5" fill="#0B0B0C" opacity=".18" filter="url(#${p}-b2)" transform="translate(0 2)"></rect>
<rect x="229" y="190" width="18" height="22" rx="6.5" fill="url(#${p}-key)" stroke="#0B0B0C" stroke-opacity=".18" stroke-width="1" vector-effect="non-scaling-stroke"></rect>
<rect x="112" y="214" width="15" height="54" rx="7.5" fill="url(#${p}-metal)"></rect>
<g clip-path="url(#${p}-sc)"><g stroke="#0B0B0C" stroke-opacity=".26" stroke-width="1"><line x1="112" x2="127" y1="210" y2="210"></line><line x1="112" x2="127" y1="214" y2="214"></line><line x1="112" x2="127" y1="218" y2="218"></line><line x1="112" x2="127" y1="222" y2="222"></line><line x1="112" x2="127" y1="226" y2="226"></line><line x1="112" x2="127" y1="230" y2="230"></line><line x1="112" x2="127" y1="234" y2="234"></line><line x1="112" x2="127" y1="238" y2="238"></line><line x1="112" x2="127" y1="242" y2="242"></line><line x1="112" x2="127" y1="246" y2="246"></line><line x1="112" x2="127" y1="250" y2="250"></line><line x1="112" x2="127" y1="254" y2="254"></line><line x1="112" x2="127" y1="258" y2="258"></line><line x1="112" x2="127" y1="262" y2="262"></line><line x1="112" x2="127" y1="266" y2="266"></line><line x1="112" x2="127" y1="270" y2="270"></line></g></g>
<rect x="112" y="214" width="15" height="54" rx="7.5" fill="none" stroke="#0B0B0C" stroke-opacity=".2" stroke-width="1" vector-effect="non-scaling-stroke"></rect>
<rect x="99" y="286" width="10" height="24" rx="5" transform="rotate(36 104 298)" fill="url(#${p}-key)" stroke="#0B0B0C" stroke-opacity=".2" stroke-width="1" vector-effect="non-scaling-stroke"></rect>
<rect x="80" y="311" width="10" height="24" rx="5" transform="rotate(40 85 323)" fill="url(#${p}-key)" stroke="#0B0B0C" stroke-opacity=".2" stroke-width="1" vector-effect="non-scaling-stroke"></rect>
${hero ? RIPPLE : ""}
<g transform="rotate(-24 72 424)">
  <ellipse cx="72" cy="424" rx="17" ry="27" fill="url(#${p}-pad)" stroke="#0B0B0C" stroke-opacity=".14" stroke-width="1" vector-effect="non-scaling-stroke"></ellipse>
  <ellipse cx="72" cy="424" rx="11" ry="19" fill="none" stroke="#0B0B0C" stroke-opacity=".07" stroke-width="1" vector-effect="non-scaling-stroke"></ellipse>
  <ellipse cx="72" cy="424" rx="3.2" ry="5.4" fill="#FF5A1F"></ellipse>
</g>
<path d="M238,22C292,20 326,34 334,78C340,118 332,170 338,230C346,300 352,380 334,440C316,494 270,520 212,520C168,520 120,512 84,496C50,482 26,458 26,426C26,394 40,372 62,356C84,340 104,318 112,286C120,240 122,170 132,110C144,48 184,24 238,22Z" fill="none" stroke="#0B0B0C" stroke-opacity=".16" stroke-width="1" vector-effect="non-scaling-stroke"></path>`;
}
