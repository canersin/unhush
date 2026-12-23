-- zapret2 GUI ek yontemleri (zapret-lib.lua gerektirir)

-- tpws "--tlsrec" karsiligi: ClientHello'yu iki TLS kaydina boler. TCP akisini birlestirip okuyan DPI'lara karsi.
-- Ikinci kayit basligi 5 bayt ekler. Yer acmak icin, oob gibi, baslangic sira numarasi SYN'de 5 geri alinir;
-- bu yuzden SYN'den baslamalidir ve alan adi listesiyle degil IP listesiyle (--ipset) kullanilir.
-- arg : pos=<marker> - bolme yeri, varsayilan midsld
function tlsrec(ctx, desync)
	local SHIFT = 5
	if not desync.track then return end
	if not desync.dis.tcp then
		if not desync.dis.icmp then instance_cutoff_shim(ctx, desync) end
		return
	end
	local key = desync.func_instance.."_syn"
	if not desync.track.lua_state[key] then
		if bitand(desync.dis.tcp.th_flags, TH_SYN+TH_ACK)~=TH_SYN then
			instance_cutoff_shim(ctx, desync)
			return
		end
		desync.track.lua_state[key] = true
	end
	if not desync.outgoing then
		if bitand(desync.dis.tcp.th_flags, TH_SYN+TH_ACK)~=TH_SYN+TH_ACK then
			instance_cutoff_shim(ctx, desync)
			return
		end
		desync.dis.tcp.th_ack = u32add(desync.dis.tcp.th_ack, SHIFT)
		return VERDICT_MODIFY
	end
	local pos = pos_get(desync, 's', false)
	if pos>1 then
		local replay, last = desync.replay, desync.replay_piece_last
		if not replay or last then instance_cutoff_shim(ctx, desync) end
		if replay then return VERDICT_DROP end -- tamami ilk parcayla gonderildi
		return
	end
	local data = desync.reasm_data or desync.dis.payload
	desync.dis.tcp.th_seq = u32add(desync.dis.tcp.th_seq, -SHIFT)
	if pos==0 or #data==0 then return VERDICT_MODIFY end

	local reclen = #data>=5 and string.byte(data,1)==0x16 and string.byte(data,4)*256+string.byte(data,5) or 0
	if reclen<2 then
		DLOG_ERR("tlsrec: TLS degil, baglanti surdurulemez")
		instance_cutoff_shim(ctx, desync)
		return VERDICT_DROP
	end
	local split = resolve_pos(data, desync.l7payload, desync.arg.pos or "midsld")
	-- ilk kayitta en az 1 bayt, ikincide en az 1 bayt kalmali
	if not split or split<7 or split>5+reclen then split = 6+bitrshift(reclen,1) end
	local n1 = split-6
	local dis = deepcopy(desync.dis)
	dis.payload = string.sub(data,1,3)..bu16(n1)..string.sub(data,6,split-1)
		..string.sub(data,1,3)..bu16(reclen-n1)..string.sub(data,split)
	DLOG("tlsrec: "..n1.."+"..(reclen-n1))
	local sent = rawsend_dissect_segmented(desync, dis)
	if not desync.replay or not sent then instance_cutoff_shim(ctx, desync) end
	return VERDICT_DROP
end
