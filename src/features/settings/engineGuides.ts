export type GuideField = "key" | "region" | "model" | "baseUrl";

export interface EngineGuide {
  cost: string;
  signupUrl: string;
  steps: string[];
  fields: GuideField[];
  /** Shown as a warning above the steps (unofficial engines). */
  warning?: string;
  /** Pre-filled value for the model or address field. */
  defaults?: { model?: string; baseUrl?: string };
}

export const engineGuides: Record<string, EngineGuide> = {
  google_free: {
    cost: "Free, no sign-up.",
    signupUrl: "",
    steps: ["Nothing to set up. Turn it on or off with the switch."],
    fields: [],
    warning:
      "This is not an official Google service. It may stop working at any time, and it is against Google's terms. For something dependable, set up DeepL or Gemini (both free and official).",
  },
  bing_free: {
    cost: "Free, no sign-up.",
    signupUrl: "",
    steps: ["Nothing to set up. Turn it on or off with the switch."],
    fields: [],
    warning:
      "This is not an official Microsoft service. It may stop working at any time. For something dependable, use the Azure key or set up DeepL.",
  },
  deepl: {
    cost: "Free plan: 500,000 characters a month. Paid plans are pay as you go.",
    signupUrl: "https://www.deepl.com/pro-api",
    steps: [
      "Open the DeepL sign-up page and create a free account.",
      "Choose the free plan. It asks for a card to check who you are, but does not charge it.",
      "Open your account page, find the Authentication Key and copy it.",
      "Paste it below, press Test key, then Save and turn on.",
    ],
    fields: ["key"],
  },
  gemini: {
    cost: "Free key, no card needed. The free plan has daily limits.",
    signupUrl: "https://aistudio.google.com/apikey",
    steps: [
      "Open Google AI Studio and sign in with a Google account.",
      "Press Create key and copy it.",
      "Paste it below, press Test key, then Save and turn on.",
    ],
    fields: ["key", "model"],
    defaults: { model: "gemini-3.5-flash-lite" },
  },
  google_cloud: {
    cost: "First 500,000 characters a month are free; after that it is billed per character.",
    signupUrl: "https://console.cloud.google.com/apis/library/translate.googleapis.com",
    steps: [
      "Open Google Cloud and create a project (a card is needed to switch on billing).",
      "Turn on Cloud Translation for the project.",
      "Under Credentials, create a key and copy it.",
      "Paste it below, press Test key, then Save and turn on.",
    ],
    fields: ["key"],
  },
  azure: {
    cost: "First 2 million characters a month are free; after that it is billed per character.",
    signupUrl: "https://portal.azure.com/#create/Microsoft.CognitiveServicesTextTranslation",
    steps: [
      "Open the Azure portal and create a Translator resource (a card is needed to sign up).",
      "Open the resource, then Keys and Endpoint. Copy Key 1 and the Region name.",
      "Paste both below, press Test key, then Save and turn on.",
    ],
    fields: ["key", "region"],
  },
  claude: {
    cost: "Pay as you go. You pay Anthropic for what you use; there is no free plan.",
    signupUrl: "https://console.anthropic.com/settings/keys",
    steps: [
      "Open the Anthropic console, sign in and add some credit.",
      "Press Create key and copy it. It is shown only once.",
      "Paste it below, press Test key, then Save and turn on.",
    ],
    fields: ["key", "model"],
    defaults: { model: "claude-haiku-4-5" },
  },
  openai: {
    cost: "Pay as you go. You pay OpenAI for what you use.",
    signupUrl: "https://platform.openai.com/api-keys",
    steps: [
      "Open the OpenAI platform, sign in and add some credit.",
      "Press Create new secret key and copy it.",
      "Paste it below, press Test key, then Save and turn on.",
    ],
    fields: ["key", "model"],
    defaults: { model: "gpt-6-luna" },
  },
  deepseek: {
    cost: "Pay as you go, and usually very cheap.",
    signupUrl: "https://platform.deepseek.com/api_keys",
    steps: [
      "Open the DeepSeek platform, sign in and add some credit.",
      "Press Create API key and copy it.",
      "Paste it below, press Test key, then Save and turn on.",
    ],
    fields: ["key", "model"],
    defaults: { model: "deepseek-flash" },
  },
  openrouter: {
    cost: "Pay as you go, with some free models. One key reaches many AI models.",
    signupUrl: "https://openrouter.ai/keys",
    steps: [
      "Open OpenRouter and sign in.",
      "Press Create key and copy it.",
      "Type the name of the model you want to use.",
      "Paste the key below, press Test key, then Save and turn on.",
    ],
    fields: ["key", "model"],
    defaults: { model: "deepseek/deepseek-chat" },
  },
  local: {
    cost: "Free. It runs on your own computer. Transtato does not include any models.",
    signupUrl: "",
    steps: [
      "Start a local model program on this computer (for example Ollama or LM Studio).",
      "Enter the address it shows. For Ollama this is usually http://127.0.0.1:11434/v1.",
      "Type the name of the model you loaded.",
      "Press Test key, then Save and turn on.",
    ],
    fields: ["baseUrl", "model"],
    defaults: { baseUrl: "http://127.0.0.1:11434/v1" },
  },
};
