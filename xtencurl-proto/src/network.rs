//! Extended (XTEN) deployment networks, canonical hosts, signing domain constants, and HTTP methods.

use vitrina::View;

/// Canonical Extended Mainnet (Arc / Starknet) REST API base URL.
pub const MAINNET_REST_URL: &str = "https://api.starknet.extended.exchange";

/// Canonical Extended Testnet (Sepolia) REST API base URL.
pub const TESTNET_REST_URL: &str = "https://api.starknet.sepolia.extended.exchange";

/// Canonical Extended Mainnet WebSocket host URL (without path).
pub const MAINNET_WS_HOST_URL: &str = "wss://api.starknet.extended.exchange";

/// Canonical Extended Testnet (Sepolia) WebSocket host URL (without path).
pub const TESTNET_WS_HOST_URL: &str = "wss://api.starknet.sepolia.extended.exchange";

/// Canonical WebSocket v1 stream path prefix.
pub const WS_V1_PATH_PREFIX: &str = "/stream.extended.exchange/v1";

/// Canonical WebSocket v2 multiplexed JSON-RPC 2.0 path.
pub const WS_V2_RPC_PATH: &str = "/stream.extended.exchange/v2/rpc";

/// Canonical Extended Mainnet WebSocket v1 base URL.
pub const MAINNET_WS_V1_BASE_URL: &str =
  "wss://api.starknet.extended.exchange/stream.extended.exchange/v1";

/// Canonical Extended Testnet (Sepolia) WebSocket v1 base URL.
pub const TESTNET_WS_V1_BASE_URL: &str =
  "wss://api.starknet.sepolia.extended.exchange/stream.extended.exchange/v1";

/// Canonical Extended Mainnet WebSocket v2 JSON-RPC URL.
pub const MAINNET_WS_V2_RPC_URL: &str =
  "wss://api.starknet.extended.exchange/stream.extended.exchange/v2/rpc";

/// Canonical Extended Testnet (Sepolia) WebSocket v2 JSON-RPC URL.
pub const TESTNET_WS_V2_RPC_URL: &str =
  "wss://api.starknet.sepolia.extended.exchange/stream.extended.exchange/v2/rpc";

/// Canonical Extended Mainnet onboarding API base URL.
pub const MAINNET_ONBOARDING_URL: &str = "https://api.starknet.extended.exchange";

/// Canonical Extended Testnet (Sepolia) onboarding API base URL.
pub const TESTNET_ONBOARDING_URL: &str = "https://api.starknet.sepolia.extended.exchange";

/// EIP-712 `signingDomain` string used for Mainnet onboarding and L1 wallet registration.
pub const MAINNET_EIP712_DOMAIN: &str = "extended.exchange";

/// EIP-712 `signingDomain` string used for Testnet onboarding and L1 wallet registration.
pub const TESTNET_EIP712_DOMAIN: &str = "starknet.sepolia.extended.exchange";

/// SNIP-12 Starknet domain name for Extended settlement signatures.
pub const SNIP12_DOMAIN_NAME: &str = "Perpetuals";

/// SNIP-12 Starknet domain version for Extended settlement signatures.
pub const SNIP12_DOMAIN_VERSION: &str = "v0";

/// SNIP-12 Starknet domain revision for Extended settlement signatures.
pub const SNIP12_DOMAIN_REVISION: u32 = 1;

/// SNIP-12 Starknet chain ID for Mainnet (`"SN_MAIN"`).
pub const MAINNET_STARKNET_CHAIN_ID: &str = "SN_MAIN";

/// SNIP-12 Starknet chain ID for Testnet (`"SN_SEPOLIA"`).
pub const TESTNET_STARKNET_CHAIN_ID: &str = "SN_SEPOLIA";

/// Mandatory HTTP/WebSocket `User-Agent` header name.
///
/// Extended's edge proxy rejects requests lacking a non-empty `User-Agent` header with HTTP 403.
pub const USER_AGENT_HEADER: &str = "User-Agent";

/// Private API authentication header name (`X-Api-Key`).
pub const X_API_KEY_HEADER: &str = "X-Api-Key";

/// Default non-empty `User-Agent` header value emitted by `xtencurl-proto`.
pub const DEFAULT_USER_AGENT: &str = concat!("xtencurl/", env!("CARGO_PKG_VERSION"));

/// Canonical SNIP-12 Starknet domain parameters for a target [`Network`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct StarknetDomainInfo {
  /// SNIP-12 domain name (`"Perpetuals"`).
  name: &'static str,
  /// SNIP-12 domain version (`"v0"`).
  version: &'static str,
  /// SNIP-12 Starknet chain ID (`"SN_MAIN"` or `"SN_SEPOLIA"`).
  chain_id: &'static str,
  /// SNIP-12 domain revision (`1`).
  revision: u32,
}

impl StarknetDomainInfo {
  /// Canonical Mainnet SNIP-12 domain (`Perpetuals` / `v0` / `SN_MAIN` / rev `1`).
  pub const MAINNET: Self = Self {
    name: SNIP12_DOMAIN_NAME,
    version: SNIP12_DOMAIN_VERSION,
    chain_id: MAINNET_STARKNET_CHAIN_ID,
    revision: SNIP12_DOMAIN_REVISION,
  };

  /// Canonical Testnet SNIP-12 domain (`Perpetuals` / `v0` / `SN_SEPOLIA` / rev `1`).
  pub const TESTNET: Self = Self {
    name: SNIP12_DOMAIN_NAME,
    version: SNIP12_DOMAIN_VERSION,
    chain_id: TESTNET_STARKNET_CHAIN_ID,
    revision: SNIP12_DOMAIN_REVISION,
  };
}

/// Target Extended (XTEN) network environment.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
pub enum Network {
  /// Production Extended Mainnet (Arc / Starknet).
  #[default]
  #[view(str = "mainnet")]
  Mainnet,
  /// Extended Sepolia Testnet.
  #[view(str = "testnet")]
  Testnet,
}

impl Network {
  /// Returns the canonical REST API base URL (without trailing slash).
  #[inline]
  pub const fn rest_base_url(self) -> &'static str {
    match self {
      Self::Mainnet => MAINNET_REST_URL,
      Self::Testnet => TESTNET_REST_URL,
    }
  }

  /// Returns the canonical WebSocket host URL (scheme + host, without path).
  #[inline]
  pub const fn ws_host_url(self) -> &'static str {
    match self {
      Self::Mainnet => MAINNET_WS_HOST_URL,
      Self::Testnet => TESTNET_WS_HOST_URL,
    }
  }

  /// Returns the canonical WebSocket v1 base URL (`/stream.extended.exchange/v1`).
  #[inline]
  pub const fn ws_v1_base_url(self) -> &'static str {
    match self {
      Self::Mainnet => MAINNET_WS_V1_BASE_URL,
      Self::Testnet => TESTNET_WS_V1_BASE_URL,
    }
  }

  /// Returns the canonical WebSocket v2 JSON-RPC 2.0 URL (`/stream.extended.exchange/v2/rpc`).
  #[inline]
  pub const fn ws_v2_rpc_url(self) -> &'static str {
    match self {
      Self::Mainnet => MAINNET_WS_V2_RPC_URL,
      Self::Testnet => TESTNET_WS_V2_RPC_URL,
    }
  }

  /// Returns the canonical onboarding API base URL.
  #[inline]
  pub const fn onboarding_base_url(self) -> &'static str {
    match self {
      Self::Mainnet => MAINNET_ONBOARDING_URL,
      Self::Testnet => TESTNET_ONBOARDING_URL,
    }
  }

  /// Returns the EIP-712 `signingDomain` string used for onboarding and L1 wallet registration.
  #[inline]
  pub const fn eip712_signing_domain(self) -> &'static str {
    match self {
      Self::Mainnet => MAINNET_EIP712_DOMAIN,
      Self::Testnet => TESTNET_EIP712_DOMAIN,
    }
  }

  /// Returns the canonical SNIP-12 Starknet signing domain metadata for this network.
  #[inline]
  pub const fn starknet_domain(self) -> StarknetDomainInfo {
    match self {
      Self::Mainnet => StarknetDomainInfo::MAINNET,
      Self::Testnet => StarknetDomainInfo::TESTNET,
    }
  }
}

/// HTTP request method used by Extended REST `/api/v1` endpoints.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "UPPERCASE"))]
pub enum HttpMethod {
  /// HTTP `GET`.
  #[view(str = "GET")]
  Get,
  /// HTTP `POST`.
  #[view(str = "POST")]
  Post,
  /// HTTP `PATCH`.
  #[view(str = "PATCH")]
  Patch,
  /// HTTP `DELETE`.
  #[view(str = "DELETE")]
  Delete,
  /// HTTP `PUT`.
  #[view(str = "PUT")]
  Put,
}
