"""The part of the maker's models that openctrl needs, written anew, so that nobody has to install the whole toolkit.

It is a Conformer encoder with relative positions, and one number per word piece at the end. The names are those of the
maker's file, so every weight finds its place, and a missing or an extra one is an error.
"""

import math

import torch
from torch import nn
from torch.nn import functional


class FeedForward(nn.Module):
    def __init__(self, size):
        super().__init__()
        self.linear1 = nn.Linear(size, 4 * size)
        self.linear2 = nn.Linear(4 * size, size)

    def forward(self, x):
        return self.linear2(functional.silu(self.linear1(x)))


class Attention(nn.Module):
    """Every moment looks at every other one, and knows how far away it is."""

    def __init__(self, size, heads):
        super().__init__()
        self.heads, self.part = heads, size // heads
        self.linear_q = nn.Linear(size, size)
        self.linear_k = nn.Linear(size, size)
        self.linear_v = nn.Linear(size, size)
        self.linear_pos = nn.Linear(size, size, bias=False)
        self.linear_out = nn.Linear(size, size)
        self.pos_bias_u = nn.Parameter(torch.empty(heads, self.part))
        self.pos_bias_v = nn.Parameter(torch.empty(heads, self.part))

    def forward(self, x, distances):
        def split(y):
            return y.view(1, -1, self.heads, self.part)

        query = split(self.linear_q(x))
        key = split(self.linear_k(x)).permute(0, 2, 3, 1)
        value = split(self.linear_v(x)).transpose(1, 2)
        place = split(self.linear_pos(distances)).permute(0, 2, 3, 1)
        by_content = (query + self.pos_bias_u).transpose(1, 2) @ key
        by_distance = self.align((query + self.pos_bias_v).transpose(1, 2) @ place)
        weights = torch.softmax((by_content + by_distance) / math.sqrt(self.part), dim=-1)
        return self.linear_out((weights @ value).transpose(1, 2).reshape(1, -1, self.heads * self.part))

    def align(self, scores):
        """From one column per distance to one column per moment: each row moves one step further than the row above."""
        moments = scores.size(2)
        padded = functional.pad(scores, (1, 0)).view(1, self.heads, -1, moments)
        return padded[:, :, 1:].view(1, self.heads, moments, -1)[..., :moments]


class Convolution(nn.Module):
    """Looks at the near neighbours. The two outer steps are plain matrices here, because only those get smaller later."""

    def __init__(self, size, width):
        super().__init__()
        self.pointwise_conv1 = nn.Linear(size, 2 * size)
        self.depthwise_conv = nn.Conv1d(size, size, width, padding=(width - 1) // 2, groups=size)
        self.batch_norm = nn.BatchNorm1d(size)
        self.pointwise_conv2 = nn.Linear(size, size)

    def forward(self, x):
        x = functional.glu(self.pointwise_conv1(x), dim=-1).transpose(1, 2)
        x = functional.silu(self.batch_norm(self.depthwise_conv(x)))
        return self.pointwise_conv2(x.transpose(1, 2))


class Layer(nn.Module):
    def __init__(self, size, heads, width):
        super().__init__()
        self.norm_feed_forward1 = nn.LayerNorm(size)
        self.feed_forward1 = FeedForward(size)
        self.norm_self_att = nn.LayerNorm(size)
        self.self_attn = Attention(size, heads)
        self.norm_conv = nn.LayerNorm(size)
        self.conv = Convolution(size, width)
        self.norm_feed_forward2 = nn.LayerNorm(size)
        self.feed_forward2 = FeedForward(size)
        self.norm_out = nn.LayerNorm(size)

    def forward(self, x, distances):
        x = x + 0.5 * self.feed_forward1(self.norm_feed_forward1(x))
        x = x + self.self_attn(self.norm_self_att(x), distances)
        x = x + self.conv(self.norm_conv(x))
        x = x + 0.5 * self.feed_forward2(self.norm_feed_forward2(x))
        return self.norm_out(x)


class Shorten(nn.Module):
    """Makes 4 or 8 steps of 10 ms into one."""

    def __init__(self, kind, factor, bands, channels, size):
        super().__init__()
        halvings = int(math.log2(factor))
        steps = [nn.Conv2d(1, channels, 3, 2, 1), nn.ReLU()]
        for _ in range(halvings - 1):
            if kind == "dw_striding":
                steps += [nn.Conv2d(channels, channels, 3, 2, 1, groups=channels), nn.Conv2d(channels, channels, 1)]
            else:
                steps += [nn.Conv2d(channels, channels, 3, 2, 1)]
            steps += [nn.ReLU()]
        self.conv = nn.Sequential(*steps)
        self.out = nn.Linear(channels * (bands >> halvings), size)

    def forward(self, features):
        x = self.conv(features.transpose(1, 2).unsqueeze(1))
        return self.out(x.transpose(1, 2).flatten(2))


class Encoder(nn.Module):
    def __init__(self, settings):
        super().__init__()
        size = self.size = settings["d_model"]
        channels = settings["subsampling_conv_channels"]
        self.pre_encode = Shorten(
            settings["subsampling"],
            settings["subsampling_factor"],
            settings["feat_in"],
            size if channels == -1 else channels,
            size,
        )
        layers = range(settings["n_layers"])
        self.layers = nn.ModuleList(Layer(size, settings["n_heads"], settings["conv_kernel_size"]) for _ in layers)

    def forward(self, features):
        x = self.pre_encode(features) * math.sqrt(self.size)
        distances = self.distances(x.size(1))
        for layer in self.layers:
            x = layer(x, distances)
        return x

    def distances(self, moments):
        """Waves of many lengths for each distance, from the furthest one before to the furthest one after."""
        steps = (moments - 1 - torch.arange(2 * moments - 1)).float().unsqueeze(1)
        speeds = torch.exp(torch.arange(0, self.size, 2).float() * -(math.log(10000.0) / self.size))
        return torch.stack([torch.sin(steps * speeds), torch.cos(steps * speeds)], dim=-1).flatten(1).unsqueeze(0)


class Recognizer(nn.Module):
    """From the features of one recording to one number per word piece and moment, for one language.

    The maker's model has a list of word pieces for each language and one sign for "nothing" that all share. Only the list of
    one language counts. The engine cannot say which, so the model chooses by itself among the languages that are allowed.
    The first moment names the language it took: it holds the first piece of that list, which stands for no sound. It names
    none if it is not sure enough, as with English, which it does not know.
    """

    PIECES = 256
    NEVER = -10000.0
    # Measured with openctrl's quiet around the recordings. See docs/plans/indian-languages.md.
    SURE_ENOUGH = -0.2

    def __init__(self, encoder, head, languages):
        super().__init__()
        self.encoder, self.head, self.languages = encoder, head, languages

    def forward(self, features, length, allowed):
        x = self.encoder(features[:, :, : length[0]])
        numbers = self.head(x.transpose(1, 2))[0].transpose(0, 1)
        pieces = numbers[:, :-1].reshape(-1, self.languages, self.PIECES)
        nothing = numbers[:, -1:].unsqueeze(1).expand(-1, self.languages, 1)
        sure = torch.log_softmax(torch.cat([pieces, nothing], dim=-1), dim=-1)
        # How well a language fits: how sure the model is on average, of sounds and of silence.
        fits = sure.max(dim=-1).values.mean(0).masked_fill(~allowed, -float("inf"))
        taken = torch.arange(self.languages) == fits.argmax(0, keepdim=True)
        chosen = (sure * taken.view(1, -1, 1)).sum(1)

        zero, minus = torch.tensor(0.0), torch.tensor(self.NEVER)
        never = minus.expand(1, self.languages, self.PIECES)
        heard = functional.pad(chosen[:, 1 : self.PIECES], (1, 0), value=self.NEVER).unsqueeze(1)
        heard = torch.where(taken.view(1, -1, 1), heard, never).flatten(1)
        heard = torch.cat([heard, chosen[:, self.PIECES :]], dim=-1)

        # Silence says nothing about the language, so only the moments with a sound count for whether it is named.
        best = chosen[:, 1 : self.PIECES].max(dim=-1).values
        sounds = (best > chosen[:, self.PIECES]).float()
        named = (best * sounds).sum() >= self.SURE_ENOUGH * sounds.sum()
        named = named & (sounds.sum() > 0)
        first = torch.arange(self.PIECES) == 0
        name = torch.where((taken.unsqueeze(1) & first & named).flatten(), zero, minus)
        none = torch.where(named, minus, zero).view(1)
        return torch.cat([torch.cat([name, none]).unsqueeze(0), heard]).unsqueeze(0), numbers
