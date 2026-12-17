import { Page } from "../Page";
import { DESCRIPTION, NAME, SITE_URL } from "../site";
import { RELEASE, RELEASES, REPO, VERSION } from "../content";

// What search engines read about the app, as schema.org data.
const APP_DATA = {
  "@context": "https://schema.org",
  "@type": "SoftwareApplication",
  name: NAME,
  description: DESCRIPTION,
  url: SITE_URL,
  image: SITE_URL + "/opengraph-image.png",
  applicationCategory: "UtilitiesApplication",
  operatingSystem: "Linux",
  softwareVersion: VERSION,
  // Only once a release exists, so search engines never get a dead link.
  ...(RELEASE ? { downloadUrl: RELEASES, datePublished: RELEASE.published } : {}),
  sameAs: [REPO],
  offers: { "@type": "Offer", price: "0", priceCurrency: "USD" },
};

export default function Home() {
  return (
    <>
      <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: JSON.stringify(APP_DATA).replace(/</g, "\\u003c") }} />
      <Page />
    </>
  );
}
